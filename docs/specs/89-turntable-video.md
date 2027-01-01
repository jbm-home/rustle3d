# 89 — Turntable video

Provenance: maintainer's functional brief (ROADMAP M104, 2026-12-31: one
turn around the draped garment in photo quality, saved as a video; MP4; few
settings: length, size, quality); our own specs 09, 14, 35 and 73; the open
standards ITU-T H.264, ISO/IEC 14496-12 and 14496-15 (MP4) and ITU-R BT.709;
general knowledge of product videos.

## Status

Done 2026-12-31, tried by the maintainer by 2027-01-01.

## User story

As a designer, I make a short video of my garment turning on the spot, to
put on a shop's page or on social media.

## Behavior

- The garment, on its avatar, turns once on the spot. It starts from the
  view of the photo scene and ends one picture before it, so that the video
  plays in a loop without a jump.
- The light and what is behind stay still in the picture, in a studio as in
  a place: the photo's lights already follow the camera (specs 14 and 35),
  and the camera goes round the vertical through the garment's middle.
- The cloth stays as it is. A walking avatar is another feature (ROADMAP,
  Later).
- An MP4 file: H.264, 30 pictures per second, no sound.

| Setting | Choices in the app | For agents and the command line |
|---|---|---|
| Length | 6, 10, 15 s | 2 to 60 s, default 10 |
| Size | 1920 × 1080, 1080 × 1080, 1080 × 1920 | any even sides up to 3840 × 2160, either way up |
| Quality | Quick, Good, Best | the same, or `samples` |

The light, the camera and the advanced settings are the photo's.

**Samples per pixel of each picture**: 16, 48 and 128, where a photo takes
16, 128 and 512. Noise shows less in pictures that follow one another, and
there are hundreds of them.

**Time**, measured on an RTX 2080 in 1920 × 1080: 45 to 63 ms per sample (a
circle skirt, the ball gown), so for 10 s about 5 minutes in Quick, 11 to 15
in Good and 30 to 40 in Best.

## UX

- **Photo** or **Video** at the top of the photo scene's panel. Video has its
  own sizes, and the view takes the video's shape; the photo's size comes
  back with Photo, or when the scene is closed.
- **Make the video…** asks where to save first, as it takes minutes: the file
  is written by itself at the end.
- Meanwhile the 3D view shows each picture as it is kept, with their number
  and the time left. The panel waits; **Stop** gives the video up and writes
  nothing. The board can still be used: the video shows the garment as it
  was at the start.

## Commands

- `render_turntable` (MCP): `render_photo`'s arguments, `seconds`, and `path`
  in the project folder (default `exports/<name>-turntable.mp4`). As
  `simulate`, it answers after `wait_s` at the latest and goes on; the same
  call takes it up again, `render_turntable_stop` stops it.
- `r3d render X.r3d --view turntable --out turn.mp4 --seconds 10`.
- Nothing changes in the project.

## As coded

- `r3d_mcp::turntable::Turntable`: one `PhotoRenderer` aimed again for each
  picture (`OrbitCamera::turned`), its pixels given to `r3d_io::video::Mp4`.
  The app, the command line and agents share it.
- `r3d_io::video`: H.264 by OpenH264 (BSD-2-Clause, built from source by the
  crate `openh264`), at one quantizer (20) for every picture, High profile, a
  key picture every two seconds; the MP4 file is written by our own code,
  its index first. At 26 the light fabrics lost their grain; at 20 the ball
  gown takes about 12 Mb/s.
- The encoder writes one warning line to stderr: it cannot hold a bit rate
  without leaving pictures out, which is what we want.
- `r3d_mcp::background`: what lets a drape or a video outlive its call.

**H.264 and patents.** Some patents on H.264 are still in force in some
countries, the last ones expected to end around 2027. OpenH264's licence
covers its code, not those patents; Cisco pays the fees only for the
binaries it distributes itself, not for a build from source such as ours. The
maintainer chose to keep it so (2026-12-31). If it ever has to change, only
`r3d_io::video` does: Cisco's binary downloaded by the user, or AV1.

## Not in this spec

- A runway walk, a zoom or another path of the camera, a part of a turn.
- Sound, text or a logo over the video.
- Playing the video in the app.

## Acceptance criteria

- The file opens in the systems' usual players, and in a browser.
- Decoded, the pictures come back in order with their colours (test).
- The garment's axis stays at the same place in every picture (test).
- Stopping writes no file (test in the app).
- An agent's call that ends before the video does not lose it (test).
