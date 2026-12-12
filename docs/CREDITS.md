# Credits

Room is made by [Hyprlab](https://hyprlab.co).

Names are kept in `data/CONTRIBUTORS`, one person per line; this page says
what each person did. When outside work lands, add both
([CONTRIBUTING.md](CONTRIBUTING.md#credit)).

## Code

No outside contributions yet.

## Third-party work

- [Inter](https://rsms.me/inter/) by Rasmus Andersson, under the SIL Open Font
  License 1.1, embedded in `static/fonts/`.
- The [LiveKit](https://livekit.io) browser client 2.23.0 by LiveKit, Inc.,
  under the Apache License 2.0, in `static/vendor/` with its end-to-end
  encryption worker (`livekit-client.e2ee.worker.mjs`): it connects each browser
  to the media server. The LiveKit server itself (Apache License 2.0) and
  [Caddy](https://caddyserver.com) (Apache License 2.0) run as their own
  containers, from their published images.
- [MediaPipe Tasks Vision](https://github.com/google-ai-edge/mediapipe) 1.2.0 and
  its selfie segmenter model by Google, under the Apache License 2.0, in
  `static/vendor/mediapipe/`: they find the person in the camera picture for
  background blur and replacement. The desktop app runs the same model with
  [tract](https://github.com/sonos/tract) by Sonos (MIT or Apache License
  2.0), whose `tract-tflite` is in `vendor/` with one MediaPipe operation
  added (`vendor/README.md`).
- LiveKit's Rust SDK and its WebRTC crates by LiveKit, Inc., under the
  Apache License 2.0, in the desktop app; `livekit`, `webrtc-sys` and
  `libwebrtc` are in `vendor/` with Room's small changes, marked in their source
  (`vendor/README.md`).
- [FFmpeg](https://ffmpeg.org) 9.1, under the GNU Lesser General Public
  License 2.1 or later, and [dav1d](https://code.videolan.org/videolan/dav1d)
  1.5.5 by VideoLAN, under the BSD 2-Clause License, built unchanged from
  their release tarballs (`clients/desktop/packaging/ffmpeg/build.sh`) and
  shipped beside the desktop app, with their licenses, to play a theater's
  films.
- The technology logos in About (`room/static/img/tech/` and the desktop app's `assets/icons/tech-*.svg`) are from [Simple Icons](https://simpleicons.org), under CC0 1.0.
- The emoji picker's list in the desktop app (`clients/desktop/assets/emoji.txt`)
  is made from Unicode's emoji-test.txt, Unicode Data Files under the
  [Unicode License v3](https://www.unicode.org/license.txt).
- The technology marks in the About section belong to their projects and are used
  to name them.
