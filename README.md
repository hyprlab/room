<p align="center">
  <img src="room/static/img/favicon.png" width="120" alt="Room logo">
</p>

<h1 align="center">Room</h1>

<p align="center">
  Self-hosted video meetings for up to 50 people.
</p>

<p align="center">
  <a href="https://room.hyprlab.co">Website</a> ·
  <a href="docs/FEATURES.md">Features</a> ·
  <a href="docs/DOCUMENTATION.md">Documentation</a> ·
  <a href="https://github.com/hyprlab/room/releases">Releases</a> ·
  <a href="https://hub.docker.com/r/hyprlab/room">Docker Hub</a>
  <br>
  <img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue">
</p>

---

Room is a video meeting server you run on your own computer, for the day the
usual service is down or out of reach. Up to 50 people meet with cameras,
microphones and shared screens, from any modern browser on a computer or
phone. Guests need no account and no app: they open the link, type a name and
join.

## Features

- Every meeting is end-to-end encrypted: audio, video, screens, chat and files
  are sealed on each person's computer and opened only on the others', never
  on the server.
- Meetings for 50, with a gallery of 9 to 49 per page, speaker view, pinning
  and spotlight, full screen and picture in picture.
- The passcode travels in the link, and a preview offers the camera and
  microphone first. A waiting room, locking and a participant limit are there
  when the host wants them.
- Hosts can mute one person or everyone, ask to unmute, rename, move people to
  the waiting room or remove them, and choose what participants may do.
- Share screens with their sound, several at once if allowed, draw on a shared
  whiteboard or on someone else's shared screen.
- Chat to everyone, the hosts or one person, with files, replies and
  reactions, plus emoji reactions and raised hands.
- A theater plays a video file from the host's computer to everyone, at its
  own quality and up to 60 frames a second.
- Polls, breakout rooms, and live captions made on each speaker's computer.
- Recording in the browser to the recording person's computer, and blurred or
  replaced backgrounds.
- Instant and scheduled meetings, a personal room with a permanent ID, and
  attendance reports.
- Works on phones, and a desktop app for Linux and Windows signs in to any
  Room server.

**[All features →](docs/FEATURES.md)**

## Installing

Room needs Docker with Docker Compose. Download the compose file, give it this
computer's address, and start it:

```sh
mkdir room && cd room
curl -O https://raw.githubusercontent.com/hyprlab/room/main/docker-compose.yml
printf 'ROOM_HOST=192.168.1.20\nROOM_HOST_IP=192.168.1.20\n' > .env   # this computer's address
docker compose up -d
```

Then open https://192.168.1.20:8443 (your address) and accept the certificate
warning once. The first visit opens the setup wizard, which creates the admin
account.

HTTPS with a real certificate, ports, the firewall, joining from the internet,
how much bandwidth 50 people need, and updating are in
[docs/DOCUMENTATION.md](docs/DOCUMENTATION.md). The desktop app is described
in [docs/DESKTOP.md](docs/DESKTOP.md).

## Documentation

| | |
| --- | --- |
| [Features](docs/FEATURES.md) | The full feature list |
| [Documentation](docs/DOCUMENTATION.md) | Installing, HTTPS, ports, capacity, configuration, proxies, backups, troubleshooting |
| [Desktop app](docs/DESKTOP.md) | What the desktop app does, how it updates and how it is built |
| [Security](docs/SECURITY.md) | End-to-end encryption, what the app defends against, reporting a problem |
| [Architecture](docs/ARCHITECTURE.md) · [API](docs/API.md) · [Design](docs/DESIGN.md) | How the pieces fit, the calls the apps make, and the design system |
| [Contributing](docs/CONTRIBUTING.md) · [Releasing](docs/RELEASING.md) · [Credits](docs/CREDITS.md) | How to contribute, how a release is made, and who made what |
| [Changelog](CHANGELOG.md) | What changed in each release |

## Privacy

What people say, show and write in a meeting is end-to-end encrypted, so the
server and the media server hold only what they can't open
([details](docs/SECURITY.md#end-to-end-encryption)). Recordings are saved on
the recording person's computer, and captions are made on each speaker's
computer. The app sends no telemetry or analytics. It contacts Cloudflare only
when Turnstile is turned on, GitHub only when an admin presses Check for
updates, and the mail server an admin sets up. The desktop app asks
room.hyprlab.co for updates.

## AI notice

Room is built by a human maintainer who uses generative AI as a development
tool. The maintainer decides what gets built, reviews the results, tests every
release and signs off on everything that ships. The app itself contains no AI
and makes no requests to AI services.

Bug reports and pull requests are welcome whether or not AI tools were
involved, and everything merged is reviewed by a person.

## Contributing

Room is maintained by Hyprlab with the help of the open source community. Bug
reports, feature requests, design feedback and code are all welcome, and a
clear bug report is often as useful as a patch. Everyone whose work is in the
app is named in [CREDITS.md](docs/CREDITS.md).
**[How to contribute →](docs/CONTRIBUTING.md)**

## Contact & support

- Website: [room.hyprlab.co](https://room.hyprlab.co)
- Issues: [github.com/hyprlab/room/issues](https://github.com/hyprlab/room/issues)
- Email: [hyprlab@proton.me](mailto:hyprlab@proton.me)
- Security issues: see [SECURITY.md](docs/SECURITY.md)
- [Buy me a coffee](https://buymeacoffee.com/hyprlab)

## License

Room is free software, licensed under the **GNU Affero General Public License
v3.0 or later** ([AGPL-3.0-or-later](LICENSE)). The third-party work it
bundles is listed in [docs/CREDITS.md](docs/CREDITS.md#third-party-work).

© 2026 Hyprlab
