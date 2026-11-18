# Credits

mass is made by [Hyprlab](https://hyprlab.co).

Names are kept in `data/CONTRIBUTORS`, one person per line; this page says
what each person did. When outside work lands, add both
([CONTRIBUTING.md](CONTRIBUTING.md#credit)).

## Code

No outside contributions yet.

## Third-party work

- [Inter](https://rsms.me/inter/) by Rasmus Andersson, under the SIL Open Font
  License 1.1, embedded in `static/fonts/`.
- The [LiveKit](https://livekit.io) browser client 2.23.0 by LiveKit, Inc.,
  under the Apache License 2.0, in `static/vendor/`: it connects each browser
  to the media server. The LiveKit server itself (Apache License 2.0) and
  [Caddy](https://caddyserver.com) (Apache License 2.0) run as their own
  containers, from their published images.
- [MediaPipe Tasks Vision](https://github.com/google-ai-edge/mediapipe) 1.2.0 and
  its selfie segmenter model by Google, under the Apache License 2.0, in
  `static/vendor/mediapipe/`: they find the person in the camera picture for
  background blur and replacement.
- The technology marks in the About section belong to their projects and are used
  to name them.
