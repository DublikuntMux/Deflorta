use std::time::Duration;

use super::*;

/// Test-only reference for the GPU's affine transform and nearest chroma loads.
pub(super) fn reference_rgba(frame: &VideoFrame) -> image::RgbaImage {
    let rows = frame.rgb_transform();
    image::RgbaImage::from_fn(frame.width(), frame.height(), |x, y| {
        let sample = |plane: &Plane, x: u32, y: u32| {
            plane.data
                [usize::try_from(u64::from(y) * u64::from(plane.stride) + u64::from(x)).unwrap()]
        };
        let uv_x = x >> u32::from(frame.subsampling.0);
        let uv_y = y >> u32::from(frame.subsampling.1);
        let samples = [
            f32::from(sample(&frame.planes[0], x, y)) / 255.0,
            f32::from(sample(&frame.planes[1], uv_x, uv_y)) / 255.0,
            f32::from(sample(&frame.planes[2], uv_x, uv_y)) / 255.0,
            1.0,
        ];
        let rgb = rows.map(|row| {
            let value: f32 = row.into_iter().zip(samples).map(|(a, b)| a * b).sum();
            num_traits::ToPrimitive::to_u8(&(value.clamp(0.0, 1.0) * 255.0).round()).unwrap()
        });
        image::Rgba([
            rgb[0],
            rgb[1],
            rgb[2],
            frame
                .alpha
                .as_ref()
                .map_or(255, |alpha| sample(alpha, x, y)),
        ])
    })
}

fn test_frame() -> VideoFrame {
    VideoFrame::copy(
        (1, 1),
        [(&[16], 1), (&[128], 1), (&[128], 1)],
        (true, true),
        ColorRange::Limited,
        ColorMatrix::Bt601,
    )
    .unwrap()
}

fn fixtures() -> GameFiles {
    GameFiles::directory(&crate::workspace_dir().join("tests/fixtures")).unwrap()
}

fn decode_frames(files: &GameFiles, path: &str) -> (Vec<Frame>, f64) {
    let (sender, mut receiver) = channel(QUEUE_AHEAD);
    let files = files.clone();
    let path = path.to_owned();
    let decoder = runtime().spawn_blocking(move || decode(&files, &path, false, &sender));
    let (frames, result) = runtime().block_on(async {
        let mut frames = Vec::new();
        while let Some(message) = receiver.recv().await {
            let Message::Frame(frame) = message else {
                unreachable!()
            };
            frames.push(frame);
        }
        (frames, decoder.await.unwrap().unwrap())
    });
    let (count, duration) = result;
    assert_eq!(usize::try_from(count).unwrap(), frames.len());
    (frames, duration)
}

#[test]
fn decodes_webm_key_and_inter_frames() {
    let files = fixtures();
    for codec in [
        "vp9",
        #[cfg(feature = "debug-formats")]
        "vp8",
    ] {
        let path = format!("{codec}-vorbis.webm");
        assert_eq!(probe_size(&files, &path).unwrap(), (64, 48));
        let (frames, duration) = decode_frames(&files, &path);
        assert_eq!(frames.len(), 6, "{codec}");
        assert!((0.6..0.7).contains(&duration), "{codec}: {duration}");
        let reference =
            image::load_from_memory(&files.read(&format!("{codec}-reference.png")).unwrap())
                .unwrap()
                .into_rgba8();
        for (index, frame) in frames.iter().enumerate() {
            let pixels = reference_rgba(&frame.image);
            assert_eq!(frame.image.dimensions(), (64, 48));
            if index > 0 {
                assert!((frame.pts - frames[index - 1].pts - 0.1).abs() < 0.001);
            }
            let mut error = 0u64;
            let mut max_error = 0u8;
            for (x, y, pixel) in pixels.enumerate_pixels() {
                let expected = reference.get_pixel(x + u32::try_from(index).unwrap() * 64, y);
                for channel in 0..3 {
                    let difference = pixel[channel].abs_diff(expected[channel]);
                    error += u64::from(difference);
                    max_error = max_error.max(difference);
                }
                assert_eq!(pixel[3], 255);
            }
            // Integer YUV conversion may round differently from FFmpeg's conversion.
            assert!(
                error < 64 * 48 * 3 * 3,
                "{codec} frame {index}: total error {error}, max {max_error}"
            );
            assert!(
                max_error <= 8,
                "{codec} frame {index}: max error {max_error}"
            );
        }
        assert_ne!(
            frames[0].image, frames[5].image,
            "{codec} must decode motion"
        );
    }
}

#[test]
fn decodes_webm_alpha_key_and_inter_frames() {
    let files = fixtures();
    for codec in [
        "vp9",
        #[cfg(feature = "debug-formats")]
        "vp8",
    ] {
        let path = format!("{codec}-alpha.webm");
        assert_eq!(probe_size(&files, &path).unwrap(), (64, 48));
        let (frames, duration) = decode_frames(&files, &path);
        assert_eq!(frames.len(), 6, "{codec}");
        assert!((duration - 0.6).abs() < 0.001, "{codec}: {duration}");
        let reference =
            image::load_from_memory(&files.read(&format!("{codec}-alpha-reference.png")).unwrap())
                .unwrap()
                .into_rgba8();
        for (index, frame) in frames.iter().enumerate() {
            let pixels = reference_rgba(&frame.image);
            assert!(
                f64::from(u32::try_from(index).unwrap())
                    .mul_add(-0.1, frame.pts)
                    .abs()
                    < 0.001
            );
            for (x, y, pixel) in pixels.enumerate_pixels() {
                let expected = reference.get_pixel(x + u32::try_from(index).unwrap() * 64, y);
                assert_eq!(pixel[3], expected[3], "{codec} frame {index} at {x},{y}");
                for channel in 0..3 {
                    assert!(pixel[channel].abs_diff(expected[channel]) <= 8);
                }
            }
            assert_eq!(pixels.get_pixel(0, 0)[3], 0);
            assert_eq!(pixels.get_pixel(63, 0)[3], 255);
            assert!(pixels.pixels().any(|pixel| (1..255).contains(&pixel[3])));
        }
        assert_ne!(
            reference_rgba(&frames[0].image).get_pixel(24, 0)[3],
            reference_rgba(&frames[5].image).get_pixel(24, 0)[3]
        );
    }
}

#[test]
fn loops_video_and_stops_when_dropped() {
    check_video_loop("vp9-vorbis.webm");
    check_video_loop("vp9-alpha.webm");
    #[cfg(feature = "debug-formats")]
    for path in ["vp8-vorbis.webm", "vp8-alpha.webm", "h264-main.mp4"] {
        check_video_loop(path);
    }
}

fn check_video_loop(path: &'static str) {
    let files = fixtures();
    let count = if crate::media::is_webm(&files, path).unwrap() {
        6
    } else {
        8
    };
    let (sender, mut receiver) = channel(QUEUE_AHEAD);
    let decoder = runtime().spawn_blocking(move || decode(&files, path, true, &sender));
    let frames = runtime().block_on(async {
        let mut frames = Vec::new();
        for _ in 0..count * 2 {
            let message = tokio::time::timeout(Duration::from_secs(5), receiver.recv())
                .await
                .unwrap()
                .unwrap();
            let Message::Frame(frame) = message else {
                panic!("loop ended")
            };
            frames.push(frame);
        }
        frames
    });
    assert!(frames[count].pts > frames[count - 1].pts);
    assert_eq!(frames[0].image, frames[count].image);
    assert_eq!(frames[count - 1].image, frames[count * 2 - 1].image);
    runtime().block_on(async {
        tokio::time::timeout(Duration::from_secs(5), async {
            while receiver.len() < QUEUE_AHEAD {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
    });
    assert!(
        !decoder.is_finished(),
        "a full queue must backpressure looping playback"
    );
    drop(receiver);
    assert!(
        runtime()
            .block_on(async {
                tokio::time::timeout(Duration::from_secs(5), decoder)
                    .await
                    .unwrap()
                    .unwrap()
            })
            .is_ok()
    );
}

#[test]
#[cfg(feature = "debug-formats")]
fn mp4_still_decodes() {
    let files = GameFiles::directory(&crate::workspace_dir().join("game")).unwrap();
    let size = probe_size(&files, "movies/intro.mp4").unwrap();
    let (frames, duration) = decode_frames(&files, "movies/intro.mp4");
    assert_eq!(frames.len(), 72);
    assert!((duration - 3.0).abs() < 0.001);
    assert!(frames.iter().all(|frame| frame.image.dimensions() == size));
    assert!(frames.windows(2).all(|pair| pair[0].pts < pair[1].pts));
}

#[test]
#[cfg(feature = "debug-formats")]
fn decodes_h264_profiles_cropping_and_reordered_frames() {
    let files = fixtures();
    for profile in ["baseline", "main", "high"] {
        let path = format!("h264-{profile}.mp4");
        assert_eq!(probe_size(&files, &path).unwrap(), (66, 50));
        let (frames, duration) = decode_frames(&files, &path);
        assert_eq!(
            frames.len(),
            8,
            "{profile}: must flush the last picture and B-frames"
        );
        assert!((duration - 0.8).abs() < 0.001);
        assert!(
            frames[0].pts.abs() < 0.001,
            "{profile}: apply the MP4 edit that removes decode delay"
        );
        assert!((frames[7].pts - 0.7).abs() < 0.001);
        let reference = image::load_from_memory(
            &files
                .read(&format!("h264-{profile}-reference.png"))
                .unwrap(),
        )
        .unwrap()
        .into_rgba8();
        for (index, frame) in frames.iter().enumerate() {
            let pixels = reference_rgba(&frame.image);
            assert_eq!(frame.image.dimensions(), (66, 50));
            if index > 0 {
                assert!((frame.pts - frames[index - 1].pts - 0.1).abs() < 0.001);
            }
            let mut error = 0u64;
            let mut max_error = 0u8;
            for (x, y, pixel) in pixels.enumerate_pixels() {
                let expected = reference.get_pixel(x + u32::try_from(index).unwrap() * 66, y);
                for channel in 0..3 {
                    let difference = pixel[channel].abs_diff(expected[channel]);
                    error += u64::from(difference);
                    max_error = max_error.max(difference);
                }
                assert_eq!(pixel[3], 255);
            }
            assert!(
                error < 66 * 50 * 3 * 3,
                "{profile} frame {index}: total error {error}, max {max_error}"
            );
            assert!(
                max_error <= 8,
                "{profile} frame {index}: max error {max_error}"
            );
        }
        assert_ne!(
            frames[0].image, frames[7].image,
            "{profile} must decode motion"
        );
    }
}

#[test]
#[cfg(feature = "debug-formats")]
fn decodes_h264_nonzero_left_and_top_crop() {
    let files = fixtures();
    let (reference, reference_duration) = decode_frames(&files, "h264-baseline.mp4");
    // Same encoded pictures, with the SPS additionally cropping four luma
    // samples from both the left and top. Chroma offsets are two samples.
    let (frames, duration) = decode_frames(&files, "h264-left-top-crop.mp4");
    assert_eq!(frames.len(), 8);
    assert_eq!(frames.len(), reference.len());
    assert!((duration - reference_duration).abs() < 0.001);
    for (index, (frame, reference)) in frames.iter().zip(&reference).enumerate() {
        assert!((frame.pts - reference.pts).abs() < 0.001);
        assert_eq!(frame.image.dimensions(), (62, 46));
        assert_eq!(reference.image.dimensions(), (66, 50));
        assert_eq!(frame.image.range, reference.image.range);
        assert_eq!(frame.image.matrix, reference.image.matrix);
        for (plane_index, (plane, reference)) in frame
            .image
            .planes
            .iter()
            .zip(&reference.image.planes)
            .enumerate()
        {
            let offset = if plane_index == 0 { 4 } else { 2 };
            let width = usize::try_from(plane.width).unwrap();
            let stride = usize::try_from(plane.stride).unwrap();
            let reference_stride = usize::try_from(reference.stride).unwrap();
            for row in 0..usize::try_from(plane.height).unwrap() {
                let start = row * stride;
                let reference_start = (row + offset) * reference_stride + offset;
                assert_eq!(
                    &plane.data[start..start + width],
                    &reference.data[reference_start..reference_start + width],
                    "frame {index}, plane {plane_index}, row {row}"
                );
            }
        }
    }
}

#[test]
fn end_event_waits_for_last_frame_duration_and_fires_once() {
    let now = Instant::now();
    let (sender, receiver) = channel(QUEUE_AHEAD);
    sender
        .blocking_send(Message::Frame(Frame {
            pts: 0.0,
            image: Arc::new(test_frame()),
        }))
        .unwrap();
    sender.blocking_send(Message::End(0.1)).unwrap();
    let mut player = VideoPlayer {
        src: "test.webm".into(),
        looping: false,
        clock: Arc::new(PlaybackClock::new(now)),
        size: Some((1, 1)),
        receiver: RefCell::new(receiver),
        state: RefCell::new(State {
            queue: VecDeque::new(),
            current: None,
            decoding_done: false,
            end_pts: 0.0,
            ended: false,
            end_reported: false,
        }),
    };
    assert!(player.frame(now).is_some());
    assert!(!player.ended());
    assert!(!player.take_ended());
    player
        .clock
        .set_suspended(true, now + Duration::from_millis(25));
    player.frame(now + Duration::from_secs(10));
    assert!(
        !player.ended(),
        "suspension must not consume the last frame's duration"
    );
    player
        .clock
        .set_suspended(false, now + Duration::from_secs(10));
    player.frame(now + Duration::from_millis(10_075));
    assert!(player.ended());
    assert!(player.take_ended());
    assert!(!player.take_ended());
}

#[test]
fn missing_and_invalid_webm_return_errors() {
    let files = fixtures();
    assert!(probe_size(&files, "missing.webm").is_err());
    assert!(webm::probe_size(&files, "vp8-reference.png").is_err());
    assert!(crate::media::is_webm(&files, "vp9-vorbis.webm").unwrap());
}

#[cfg(not(feature = "debug-formats"))]
#[test]
fn rejects_unconverted_mp4_and_vp8_video() {
    let files = fixtures();
    assert!(probe_size(&files, "h264-main.mp4").is_err());
    assert!(probe_size(&files, "vp8-vorbis.webm").is_err());
}
