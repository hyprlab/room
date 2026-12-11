# Vendored crates

LiveKit's WebRTC crates, at the versions the `livekit` crate takes, with
small changes Room needs, used through `[patch.crates-io]` in the
workspace's `Cargo.toml`. Each change is marked `Room:` in the source.

| Crate | Version | Change |
| --- | --- | --- |
| `webrtc-sys` | 0.3.55 | A remote audio track's playout volume (`AudioTrack::set_volume`); a playout mixer of our own, given to the media engine, that local sound can join (`add_playout_source`, `ensure_playout`) |
| `libwebrtc` | 0.4.2 | Their Rust side: `RtcAudioTrack::set_volume`, `native::audio_mixer::add_playout_source` |
| `tract-tflite` | 0.23.11 | MediaPipe's custom `Convolution2DTransposeBias`, which the selfie segmenter (backgrounds) needs, read as tract's `Deconv` (`ops/cnn.rs`) |

The first two are LiveKit's, under the Apache License 2.0 (their own
notices are kept); `tract-tflite` is Sonos's tract, under the MIT or Apache
License 2.0. When `livekit` or `tract` move to newer versions, copy those
from the registry and make the changes again.
