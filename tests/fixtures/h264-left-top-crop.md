# H.264 left and top crop regression

`h264-left-top-crop.mp4` reuses every encoded picture from
`h264-baseline.mp4`, changing only SPS metadata and remuxing the container:

```sh
ffmpeg -nostdin -hide_banner -loglevel error -y \
  -i tests/fixtures/h264-baseline.mp4 -map 0:v:0 -c:v copy \
  -bsf:v h264_metadata=crop_left=4:crop_top=4:crop_right=14:crop_bottom=14 \
  tests/fixtures/h264-left-top-crop.mp4
```

The coded picture is 80×64, with SPS crop offsets `(left, right, top, bottom)`
of `(2, 7, 2, 7)` in 4:2:0 crop units. This removes `(4, 14, 4, 14)` luma
samples, producing eight 62×46 frames. The original baseline's left and top
offsets are zero, and its visible dimensions are 66×50.

The regression compares every decoded Y/U/V row with the corresponding region
of the baseline picture: offset `(4, 4)` for luma and `(2, 2)` for chroma.
This reference is exact because the bitstream picture data is unchanged.
Both nonzero offsets matter: oxideav-h264 0.1.9 already applies the SPS crop
when packing output planes, so applying either offset again truncates or
shifts the image.

FFmpeg independently verifies that the reference crop and the SPS-cropped
output have identical frame hashes with these commands. `+unaligned` allows
the decoder to honor the exact left crop without rounding for alignment.

```sh
ffmpeg -nostdin -hide_banner -loglevel error \
  -i tests/fixtures/h264-baseline.mp4 \
  -vf crop=62:46:4:4 -f framemd5 -
ffmpeg -nostdin -hide_banner -loglevel error -flags +unaligned \
  -i tests/fixtures/h264-left-top-crop.mp4 -f framemd5 -
```
