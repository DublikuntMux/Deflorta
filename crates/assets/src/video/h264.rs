use std::io::BufReader;
use std::sync::Arc;
use tokio::sync::mpsc::Sender;

use super::{ColorMatrix, ColorRange, Frame, Message, VideoFrame};
use crate::files::{GameFiles, GameReader};
use anyhow::{Context, Result, bail, ensure};
use mp4::WriteBox;
use oxideav_core::{
    CodecId, CodecParameters, Decoder, Error, MatrixCoefficients, Packet, PixelFormat, TimeBase,
};
use oxideav_h264::h264_decoder::H264CodecDecoder;

type Mp4Reader = mp4::Mp4Reader<BufReader<GameReader>>;

fn open_reader(files: &GameFiles, path: &str) -> Result<Mp4Reader> {
    let file = files.open_file(path)?;
    let size = file.size()?;
    Ok(mp4::Mp4Reader::read_header(file.buffered(), size)?)
}

fn video_track(reader: &Mp4Reader) -> Result<&mp4::Mp4Track> {
    reader
        .tracks()
        .values()
        .find(|track| matches!(track.media_type(), Ok(mp4::MediaType::H264)))
        .context("no H.264 video track")
}

pub(super) fn probe_size(files: &GameFiles, path: &str) -> Result<(u32, u32)> {
    let reader = open_reader(files, path)?;
    let track = video_track(&reader)?;
    Ok((u32::from(track.width()), u32::from(track.height())))
}

pub(super) fn decode(
    files: &GameFiles,
    path: &str,
    looping: bool,
    sender: &Sender<Message>,
) -> Result<(u64, f64)> {
    let mut offset = 0.0;
    let mut frames = 0;
    loop {
        if sender.is_closed() {
            return Ok((frames, offset));
        }
        let mut reader = open_reader(files, path)?;
        let track = video_track(&reader)?;
        let track_id = track.track_id();
        ensure!(track.timescale() > 0, "MP4 video timescale is zero");
        let time_base = TimeBase::from_rate(track.timescale());
        let duration = track.duration().as_secs_f64();
        let timeline_offset = presentation_offset(&reader, track)?;
        let avcc = &track
            .trak
            .mdia
            .minf
            .stbl
            .stsd
            .avc1
            .as_ref()
            .context("missing H.264 sample description")?
            .avcc;
        let mut extra = Vec::new();
        avcc.write_box(&mut extra)?;
        let mut decoder = H264CodecDecoder::new(CodecId::new("h264"));
        // WriteBox includes the eight-byte MP4 box header; the codec needs its payload.
        decoder.consume_extradata(&extra[8..])?;
        let count = reader.sample_count(track_id)?;
        let previous_frames = frames;
        for id in 1..=count {
            if sender.is_closed() {
                return Ok((frames, offset + duration));
            }
            let sample = reader
                .read_sample(track_id, id)?
                .context("missing MP4 video sample")?;
            let dts = i64::try_from(sample.start_time).context("MP4 timestamp overflow")?;
            let pts = dts
                .checked_add(i64::from(sample.rendering_offset))
                .context("MP4 presentation timestamp overflow")?;
            let packet = Packet::new(track_id, time_base, sample.bytes.to_vec())
                .with_dts(dts)
                .with_pts(pts);
            decoder
                .send_packet(&packet)
                .with_context(|| format!("decoding MP4 sample {id}"))?;
            if !drain(
                &mut decoder,
                time_base,
                offset + timeline_offset,
                sender,
                &mut frames,
            )? {
                return Ok((frames, offset + duration));
            }
        }
        // Finalize the last picture and drain B-frames still held for reordering.
        decoder.flush()?;
        if !drain(
            &mut decoder,
            time_base,
            offset + timeline_offset,
            sender,
            &mut frames,
        )? || !looping
            || duration <= 0.0
            || frames == previous_frames
        {
            return Ok((frames, offset + duration));
        }
        log::trace!("Looping video {path}");
        offset += duration;
    }
}

/// Map media timestamps onto the movie timeline. Encoders commonly use an edit
/// to remove the initial decode delay of B-frames.
fn presentation_offset(reader: &Mp4Reader, track: &mp4::Mp4Track) -> Result<f64> {
    let mut offset = 0.0;
    if let Some(edits) = track.trak.edts.as_ref().and_then(|edts| edts.elst.as_ref()) {
        ensure!(reader.timescale() > 0, "MP4 movie timescale is zero");
        for edit in &edits.entries {
            ensure!(
                edit.media_rate == 1 && edit.media_rate_fraction == 0,
                "MP4 video playback requires normal-rate edits"
            );
            // The mp4 crate stores the signed -1 (empty edit) as an unsigned value.
            let empty = if edits.version == 1 {
                u64::MAX
            } else {
                u64::from(u32::MAX)
            };
            if edit.media_time == empty {
                offset += TimeBase::from_rate(reader.timescale()).seconds_of(
                    i64::try_from(edit.segment_duration).context("MP4 edit duration overflow")?,
                );
            } else {
                offset -= TimeBase::from_rate(track.timescale()).seconds_of(
                    i64::try_from(edit.media_time).context("MP4 edit timestamp overflow")?,
                );
                break;
            }
        }
    }
    Ok(offset)
}

/// Returns false when the player has been dropped.
fn drain(
    decoder: &mut H264CodecDecoder,
    time_base: TimeBase,
    offset: f64,
    sender: &Sender<Message>,
    frames: &mut u64,
) -> Result<bool> {
    ensure!(
        decoder.decode_error_count() == 0,
        "H.264 slice decoding failed"
    );
    loop {
        let frame = match decoder.receive_frame() {
            Ok(oxideav_core::Frame::Video(frame)) => frame,
            // Announces a mid-stream shape change that `output_params` already reports.
            Ok(oxideav_core::Frame::StreamParams(_)) => continue,
            Ok(_) => bail!("H.264 decoder returned a non-video frame"),
            Err(Error::NeedMore | Error::Eof) => return Ok(true),
            Err(error) => return Err(error.into()),
        };
        let pts = time_base.seconds_of(frame.pts.context("H.264 frame has no timestamp")?) + offset;
        // The shape of the frame just returned, not of the latest parsed SPS.
        let params = decoder
            .output_params()
            .context("missing H.264 output parameters")?;
        let image = to_planar(&frame, &params)?;
        if sender
            .blocking_send(Message::Frame(Frame {
                pts,
                image: Arc::new(image),
            }))
            .is_err()
        {
            return Ok(false);
        }
        *frames += 1;
    }
}

fn to_planar(frame: &oxideav_core::VideoFrame, params: &CodecParameters) -> Result<VideoFrame> {
    ensure!(
        params.pixel_format == Some(PixelFormat::Yuv420P),
        "H.264 playback requires 8-bit 4:2:0 video"
    );
    let [y, u, v] = frame.planes.as_slice() else {
        bail!("H.264 frame must contain three image planes");
    };
    let signal = params.color_signal;
    let range = if signal.range == oxideav_core::ColorRange::Full {
        ColorRange::Full
    } else {
        ColorRange::Limited
    };
    let matrix = match signal.matrix {
        MatrixCoefficients::BT709 => ColorMatrix::Bt709,
        MatrixCoefficients::SMPTE_ST240 => ColorMatrix::Smpte240,
        MatrixCoefficients::BT2020_NCL => ColorMatrix::Bt2020,
        _ => ColorMatrix::Bt601,
    };
    // The decoder already applies the SPS crop to all three output planes.
    VideoFrame::copy(
        (
            params.width.context("H.264 output width is missing")?,
            params.height.context("H.264 output height is missing")?,
        ),
        [
            (&y.data, u32::try_from(y.stride)?),
            (&u.data, u32::try_from(u.stride)?),
            (&v.data, u32::try_from(v.stride)?),
        ],
        (true, true),
        range,
        matrix,
    )
}
