<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/hyprlab/room/main/room/static/img/logo-dark.svg">
    <img src="https://raw.githubusercontent.com/hyprlab/room/main/room/static/img/logo-light.svg" width="232" alt="Room">
  </picture>
</h1>

<p align="center"><strong>Self-hosted video meetings</strong></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0 license"></a>
</p>

Room is a video meeting server you run on your own computer, for the day the
usual service is down or out of reach. Up to 50 people meet with cameras,
microphones and shared screens, from any modern browser on a computer or
phone. Guests need no account and no app: they open the link, type a name and
join.

## Features

- **End-to-end encrypted**, always: audio, video, screens, chat and files are
  sealed on each person's computer and opened only on the others', never on
  the server, with a security code to compare ([docs/SECURITY.md](docs/SECURITY.md#end-to-end-encryption))
- **Meetings for 50**: gallery view of 9 to 49 per page, speaker view, pinning
  and spotlight, hide self or non-video tiles, full screen, picture in picture
- **Joining by link**: the passcode travels in the link; a camera and
  microphone preview with device choice; a waiting room, locking and a
  participant limit when the host wants them
- **Host controls**: mute one or all, ask to unmute or start video, stop
  video, make host or co-host, rename, put in the waiting room, remove, claim
  host with a host key, and a Security menu for what participants may do
- **Sharing**: screens with their sound, several at once if allowed, a shared
  whiteboard, and drawing on someone else's shared screen
- **Talking**: chat to everyone, the hosts or one person, with files, replies,
  reactions and saving; emoji reactions, raised hands and yes, no, slower,
  faster and away
- **Theater**: a meeting for watching a video together. The host plays a
  file from their computer at its own quality and frame rate, up to 60 a
  second, with chat beside it and reactions raining down over the picture
- **Polls**, **breakout rooms** (automatic, manual or by choice, with
  broadcasts, help requests, a timer and a countdown) and **live captions**,
  made on each speaker's computer, with a transcript to save
- **Recording** in the browser, saved to a file on the recording person's
  computer
- **Backgrounds**: blur, pictures or your own image, and low-light correction
- **For hosts**: instant and scheduled meetings (repeating, calendar files,
  invitations), a personal room with a permanent ID, and attendance reports
  with polls
- **For admins**: a setup wizard, users, a dashboard of live meetings
- Works on phones: a two-by-two gallery, swiping between pages, and a toolbar
  that fits
- **A desktop app** for Linux, laid out like Zoom's, that signs in to any
  Room server or joins a meeting by its link ([docs/DESKTOP.md](docs/DESKTOP.md))

## Install with Docker Compose

```sh
mkdir room && cd room
curl -O https://raw.githubusercontent.com/hyprlab/room/main/docker-compose.yml
printf 'ROOM_HOST=192.168.1.20\nROOM_HOST_IP=192.168.1.20\n' > .env   # this computer's address
docker compose up -d
```

Then open https://192.168.1.20:8443 (your address) and accept the
certificate warning once. The first visit opens the setup wizard. HTTPS with
a real certificate, ports, the firewall, joining from the internet and how
much bandwidth 50 people need are in
[docs/DOCUMENTATION.md](docs/DOCUMENTATION.md).

## Documentation

| | |
| --- | --- |
| [Documentation](docs/DOCUMENTATION.md) | Configuration, deployment, backups |
| [Architecture](docs/ARCHITECTURE.md) | How the pieces fit, and why |
| [Contributing](docs/CONTRIBUTING.md) | Commits, prose style, tests |
| [Releasing](docs/RELEASING.md) | Versions, the beta and stable channels |
| [Changelog](CHANGELOG.md) | What changed in each release |

## AI notice

Room is built by a human maintainer who uses generative AI as a development
tool. The maintainer decides what gets built, reviews the results, tests every
release and signs off on everything that ships. Commits are made under the
maintainer's name; the tool is declared here once, for the whole repository,
instead of in a trailer on every commit. The app itself contains no AI and
makes no requests to AI services.

## License

Room is free software, licensed under the **GNU Affero General Public License
v3.0 or later** ([AGPL-3.0-or-later](LICENSE)).

© 2026 Hyprlab
