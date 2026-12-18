# The desktop app

Room's desktop app signs in to any Room server and runs its meetings in a
native window, drawn with [GPUI](https://gpui.rs) (Zed's GPU-accelerated
interface framework) rather than a browser. It speaks to the server through
the same calls as the web app ([API.md](API.md)) and to LiveKit through
LiveKit's own Rust SDK, so a meeting can hold web and desktop people at once.
Linux comes first, as an AppImage and as a Flatpak from the downloads
site's repository, which keeps it up to date; Windows follows, as an
installer (MSI), and macOS will from the same code. Each is built for
x86_64 and for ARM (aarch64), the ARM ones on GitHub's ARM runners
([RELEASING.md](RELEASING.md#desktop-app)).

## What it does

- **First screen**, as Zoom's: Join a meeting, or Sign in. Joining needs no
  account: a meeting link carries its server and passcode; an ID alone takes
  the server's address too.
- **Sign in** to a server, or create an account where it takes new ones,
  as the web app's page (`sign_in.rs`, `sign_in_side.rs`): the form, with
  Keep me signed in, and beside it on a wide window the accent panel of the
  meetings the server's hosts list there, each to join as a guest; then the
  portal. The web app's way in, the
  tunnel of video tiles drawn on the computer's cores (`warp.rs`, the web
  app's shader ported), is kept but off (`warp::PLAYS`).
  With Keep me signed in, the session is kept between runs
  (`~/.config/room/accounts.json`, readable only by you), so the app opens
  signed in.
- **The portal**, laid out as the web app's: the sidebar (Home, Meetings,
  Recordings, Dashboard for admins, Join a meeting, and at its foot your
  picture and name, which open Settings at Account, with Settings and Sign
  out), the top bar (Schedule, New
  meeting), and the pages. Home has New meeting, Join, Schedule and Copy my
  room link, the time, and a list switched between In progress (first: every
  meeting running on the server, to join at once; another's still asks its
  passcode) and Scheduled (the next seven days and the meetings always
  available), current every 20 seconds as on the web.
  Meetings has Upcoming, Always available, Previous (a table, each with its
  Report) and Personal room (its card, with the host key); each meeting
  opens its page (`pages.rs`: its facts and tools, the polls written ahead
  for it, `poll_dialog.rs`, and its past sessions), and a report shows the
  attendance, polls and recordings. Deleting a meeting offers Undo.
  Recordings are cards that open in this computer's player, to download or
  delete. Dashboard (`dashboard.rs`) has the server's numbers and the
  meetings running, to join or end.
- **Schedule** or **edit** a meeting (`schedule_dialog/`), with every field
  of the web app's form: topic, description, theater, no set time, when in
  the meeting's time zone, duration, time zone, repeats, passcode,
  alternative hosts, and the meeting's options.
- **Settings** takes the whole window, as Flaq's does: its sections where
  the sidebar was, a back arrow (or Escape, or the gear) to return. Preferences: Account
  (picture, name, timezone, personal room and host key, password), Meetings
  (how new meetings start out), Audio & video (this computer's camera,
  microphone and speaker, then the account's preferences), Keyboard
  shortcuts. Server, for admins only (the server sends it to no
  one else and checks every change again): General (sign-up, people per meeting, the background work), Users (add,
  reset a password, make admin, delete), Security (Turnstile; turning
  it on takes its challenge, which needs a browser, so the button opens
  the website's Security section) and Email (the mail server that sends
  links for forgotten passwords, and a test message). Sign-in has Forgot
  your password?, which asks the server to email that link. About, as the web app's
  (`settings/about.rs`): the wordmark, the version, its license, who
  built it, the server, updates and the links to what's new, the source
  and issues. All but the devices are the account's, saved on
  the server, and meetings in the app follow them (`meeting/choices.rs`): joining muted or without video,
  the preview, asking before leaving, mirror, HD, names on video, hiding
  self or non-video tiles, people per page, and the microphone's
  processing.
- **A meeting** opens in its own window:
  - the preview: the camera, the microphone and camera to join with, the
    name, the passcode when the link didn't carry it;
  - the waiting room, and waiting for the host;
  - the top bar: the meeting's information (ID, host, passcode, invite
    link, and the security code everyone compares), Recording and Locked,
    the timer, Speaker or Gallery, full screen;
  - end-to-end encryption, always (room-core's `e2ee.rs`, the same exchange
    as the browser's, [SECURITY.md](SECURITY.md#end-to-end-encryption)):
    media and data sealed with LiveKit's per-participant keys, chat sealed
    before it is sent;
  - the stage: Gallery (25 a page, tiles as large as fit), Speaker (whoever
    is spotlighted, else pinned, else speaks, the rest above), and a shared
    screen large with the cameras beside it. Tiles show the name, a pin, a
    muted microphone, a raised hand, feedback and reactions, and outline
    whoever is speaking. Pin, on anyone's right-click menu, puts them first
    on this screen only, up to nine, as the web app does;
  - a theater (`meeting/theater.rs`, `film_bar.rs`): the screen always,
    a marquee before the show, the film with where it is, its quality
    (Auto, 720p, 360p) and reactions raining down; the host plays a file
    (room-core's `film.rs`) with play, pause, a jump back, their own
    volume, another file and stop. Full screen (`meeting/cinema.rs`)
    gives the film the whole screen, and its View menu shows the film
    alone, the film with everyone in a strip under it that scrolls
    sideways, or everyone in Speaker or Gallery. The sidebar (Chat and
    Participants) floats over it on the right, pinned or sliding away
    until the pointer reaches the edge (a private message brings it out
    for a moment). The meeting's top bar and toolbar come in while the
    pointer is at the top or the foot, or stay, the film fitting between
    them; the toolbar's Film controls keeps the film's controls over its
    foot; Escape leaves. The chat's settings there set how solid its
    background is, and can put it beside the film instead, on solid
    black, the film shrinking while it is pinned out;
  - the toolbar: Mute and Video with their device menus (which also open
    Settings at Audio & video), Security (hosts),
    Share screen, Reactions (emoji, raise hand, feedback), More (copy the
    invite link, hide self view, hide non-video participants), Sidebar,
    and Leave, or End for the host;
  - the sidebar, open from joining, with Chat and Participants switched by
    a segmented control at its head;
  - Participants: everyone, with the waiting room for hosts (Admit, Admit
    all, Remove), and a host's menu per person (mute, ask to unmute or
    start video, rename, spotlight, make host or co-host, lower hand, put
    in the waiting room, remove), Mute all, Lower hands, Invite;
  - Chat in conversations, as Zoom has them (`meeting/convos.rs`): a row
    of circles over it, Everyone first, then the hosts and each person
    there's a private chat with, each with its unread count, and a plus
    to start one; a private chat someone starts appears there. The
    chosen one decides what shows, whom the message box writes to (its
    placeholder says), and the line under the row says who reads it.
    Messages are pills as iMessage has them (mine on the right): replies
    quote the message they answer, and a drawer on hover reacts with six quick
    emoji or any emoji from the picker (`meeting/picker.rs`, its list
    made by `dev/emoji-list.py` from Unicode's emoji-test.txt). The
    message box (`meeting/composer.rs`) grows with the text up to 300
    pixels, then scrolls; Enter sends and Shift+Enter starts a line. A
    message holds 4000 characters: the count shows from 3900, yellow, red
    from 4000, and a longer one is offered as several messages, cut where
    a paragraph, sentence or word ends;
  - right-click menus (`meeting/context.rs`), in meetings and theaters: on
    someone's tile or row (message privately; my own microphone, camera,
    hand and name; a host's moderation), on a chat message (reply, react,
    copy, message the sender privately, delete), on someone waiting
    (admit, remove), and on the stage (the view, full screen, what shows;
    in a theater, play, share, stop or the picture's quality);
  - what the server says: muted, asked to unmute, made host, moved to the
    waiting room or a breakout room, the meeting ended.

  - the browser's other meeting tools, in the same places: polls, breakout
    rooms, captions from others and the transcript, files in chat,
    backgrounds and low-light adjustment, connection statistics, the
    meeting's own Settings, the whiteboard and annotation on a shared
    screen (`meeting/board.rs`, `annotate.rs`, room-core's `sketch.rs`), and
    Record (`meeting/recorder.rs`, room-core's `record/`): the stage's
    picture as the browser draws it and everyone's sound, encoded with the
    VP8 and Opus that LiveKit's WebRTC carries and written to a WebM in
    Downloads as it goes; nothing goes to the server;
  - Share screen with its sound (room-core's `system_sound/`): every
    other app's sound and never the meeting's own. On Windows, WASAPI's
    process loopback, everything but Room's own process (Windows 11, or
    Windows 10 from build 20348); on Linux, linked to a recording node of
    Room's in PipeWire (`pw-record`, `pw-link`) or recorded stream by
    stream from PulseAudio (`parec`), which the Flatpak uses.

Not yet in the app: a meeting's report.

## Updates

The app updates itself as Sparkle-style apps do (`updates.rs`, with
room-core's `update/` doing the finding and fetching). Ten seconds after it
starts, and every six hours, it asks room.hyprlab.co for the newest Room on
its channel: a beta follows the betas and the stable releases, a stable
release only the stable ones.

- An AppImage reads the site's zsync file for its channel and processor,
  downloads the new AppImage beside itself in the background, and keeps it
  only if its size and SHA-1 match. A round button then appears at the
  sidebar's foot beside Settings (and on the first screen); a click puts
  the new AppImage in place and restarts into it. Not clicked, it takes
  the old one's place as the app quits.
- The installed Windows app reads the site's WinSparkle feed, downloads the
  installer for its processor, and keeps it only if the site's Ed25519
  signature over it checks out (the key is in `update/get.rs`). The button
  runs it with a progress bar, and the installer opens Room again; at quit
  it runs silently.
- A Flatpak finds the version the same way, but nothing downloads until the
  button is clicked: it asks the desktop's Flatpak portal to install the
  update from the site's repository (which may ask for a password), then
  starts the new version.
- Any other copy (one run from cargo, say) shows the button too, and it
  opens room.hyprlab.co.

Settings > About says where updates stand, with a button to look now.
`cargo run -p room-core --example update-check -- 1.0.0-beta.0` does what
the updater does against the live site, without installing anything.

## How it is built

```
Cargo.toml                  the workspace: the version is the server's
crates/room-core/           without UI
  src/api.rs                the server's calls, with its cookies and CSRF token
  src/cookies.rs            the cookie jar, kept between runs
  src/accounts.rs           what is kept on this computer
  src/models.rs             what the server answers
  src/protocol.rs           the room's metadata, attributes, the server's messages
  src/call.rs               the LiveKit room: audio, camera, screen, feeds, events
  src/camera.rs             the camera, through Video4Linux
  src/screen.rs             sharing the screen, through WebRTC's capturer
  src/film.rs               a theater's film, decoded by the FFmpeg the app carries
  src/monitor.rs            the host's film sound, in WebRTC's own playout
  src/frames.rs             a video's newest picture, for the window
  examples/                 smoke (joins from the command line), sign-in
clients/desktop/            the app (binary `room`)
  src/app.rs                the main window: first screen, sign-in, portal, dialogs
  src/portal.rs             the sidebar and top bar; home_page.rs, lists.rs
  src/meeting/              the meeting window, one file per concern
  src/settings/             the settings window, a file per group of sections
  src/warp.rs               the way in after a sign-in (off)
  src/appimage.rs           an AppImage's desktop file and icon, written at start
  assets/                   Inter, the icons (dev/icons.py), the logo, the emoji font
  dev/                      sync, fmt, headless, icons, emoji-font, windows (the ThinkPad)
  packaging/ffmpeg/         FFmpeg for Linux and Windows, built from source
  packaging/linux/          the AppImage, the Flatpak (flatpak/), and the icon in every size
  packaging/windows/        the installer (WiX), its build script and the icon
  packaging/macos/          the icon as .icns
  build.rs                  room.exe's icon and version details, on Windows
```

- **Audio** is WebRTC's own device module (`PlatformAudio`), PulseAudio or
  PipeWire on Linux, with its echo cancellation, noise suppression and gain
  control: the same processing as Chrome's.
- **Video** is VP8 with simulcast, as the web app sends. A tile asks
  LiveKit for the low layer, a large tile for the full one, and a tile off
  the page for nothing (`Call::want_cameras`).
- **Pictures** are converted to BGRA on LiveKit's threads, scaled to the
  largest size a tile is drawn, and only the newest is kept; the window
  takes new ones 30 times a second (60 in a theater) and drops the old
  (`meeting/mod.rs`).
- **Sharing** on Wayland asks the desktop which screen or window to share
  (xdg-desktop-portal, PipeWire); on X11 it shares the first screen. In a
  theater it goes at up to 60 frames a second, and the window draws 60.
- **A film** is two FFmpeg processes started at the same place (`-ss`,
  `-re`): the picture as I420 into a screencast source, at the film's own
  rate up to 60 and no wider than 1920, sent in three sizes; the sound as
  16-bit stereo at 48 kHz into an audio source and into WebRTC's own
  playout (`monitor.rs`), so the host hears it on the meeting's speaker and
  echo cancellation hears it too. Pausing ends both; playing or seeking
  starts them again.
- **FFmpeg ships with the app**: `ffmpeg` and `ffprobe` beside the binary
  (the AppImage's `usr/bin`, the installed folder on Windows), found there
  first and on the path in a development build. `packaging/ffmpeg/build.sh`
  builds them from the release tarballs, pinned by hash, static, under the
  LGPL, with only what reading a film takes (the common containers and
  their decoders, AV1 through dav1d): about 12 MB each. Linux's is built in
  the AppImage's container for the machine's own processor, Windows'
  cross-compiled there, x64 with MinGW (`packaging/ffmpeg/windows.sh`) and
  ARM64 with llvm-mingw (`build.sh windows-arm64`, pinned by hash, since
  MinGW's GCC can't target it); each is kept in a volume and built once.
- **The film volume** sets how loud films play, apart from voices: others'
  through a remote track's own playout volume, the host's own through its
  source in the playout. LiveKit's Rust SDK has neither, so `webrtc-sys` and
  `libwebrtc` are vendored with those added (`vendor/README.md`), through
  `[patch.crates-io]`.

## Building and testing

The app builds on a Linux machine with Rust, podman or docker, and these
packages (Fedora names): `alsa-lib-devel clang-devel glib2-devel
pipewire-devel`. Here that is saginaw (`jason@10.0.1.23`, in `~/Dev/room`),
since the development server has no Rust:

```sh
clients/desktop/dev/sync.sh             # copy the working tree there
clients/desktop/dev/fmt.sh              # cargo fmt there, formatted files back
ssh jason@10.0.1.23 'cd Dev/room && tools/check.sh desktop'
ssh jason@10.0.1.23 'cd Dev/room && clients/desktop/packaging/linux/build-appimage.sh'
```

`tools/check.sh desktop` runs `cargo fmt --check`, clippy with warnings as
errors and the tests. The AppImage is built in an Ubuntu 22.04 container,
so it runs on any distribution with glibc 2.35 or newer, and lands in
`clients/desktop/dist/`. `packaging/linux/build-flatpak.sh` then makes the
Flatpak from it: the same binary and FFmpeg on the Freedesktop runtime,
since flatpak-builder has no network for WebRTC's prebuilt library. Its
permissions are the network, the display, the GPU and camera
(`--device=all`) and PulseAudio; screen sharing and file choosers go through
the desktop's portals. A Flatpak keeps its settings in
`~/.var/app/org.hyprlab.Room`, apart from an AppImage's, so moving from one
to the other means signing in again.

For screenshots without a screen, `dev/headless.sh start target/debug/room`
runs it on Xvfb with software Vulkan (`shot FILE`, `stop`); drive it with
xdotool. `packaging/linux/try-appimage.sh APPIMAGE NAME` does
the same for a built AppImage in a clean Ubuntu 24.04 container, as a fresh
desktop would run it, and fails unless it starts and draws; the ARM build
is checked that way. With `PORTAL=1` it runs in a D-Bus session of its own with the
desktop portal, so a file chooser opens there too. `ROOM_FAKE_CAMERA=1` adds a test camera that draws moving bands,
and `cargo run --example sign-in -- URL EMAIL PASSWORD` (with the same
`XDG_CONFIG_HOME`) opens it signed in. `cargo run --example smoke -- URL
guest CODE PASSCODE` puts a second person, with the test camera, in a
meeting.

## Windows

The app builds on Windows with Rust's MSVC toolchain (the Visual Studio
Build Tools' C++ workload) and, for the installer, the WiX 5 tool (`dotnet
tool install --global wix --version 5.0.2`, on .NET 8). Here that is the
ThinkPad (`jason@10.0.1.35`, its copy of the tree in `C:\room`). On it, from
the root:

```
cargo run -p room-desktop
powershell -ExecutionPolicy Bypass -File clients\desktop\packaging\windows\build-msi.ps1
```

The second leaves `clients/desktop/dist/Room-<version>-<arch>.msi`, for
the processor Rust builds for: `x86_64` there, `aarch64` on an ARM machine.
A release builds the x86_64 one from the tag with `tools/build-windows.sh`
over ssh, and the ARM one on GitHub's ARM runner
([RELEASING.md](RELEASING.md#desktop-app)).

- **The installer** (`room.wxs`) installs for the one user, with no
  administrator, to `%LOCALAPPDATA%\Programs\Room`, with a Start menu entry
  carrying the app's identity (`org.hyprlab.Room`, which its taskbar button
  uses), and opens the app once it is in. Its version is the release's
  numbers only, so same-version upgrades are allowed for the betas.
- **The C runtime is linked statically** (`.cargo/config.toml`, for x64
  and ARM64): LiveKit's WebRTC is prebuilt that way, and the link fails
  otherwise.
- **The window** keeps Room's own buttons; Windows draws the corners and
  works them as its caption buttons, so snapping and dragging behave as in
  any Windows app (`chrome.rs`).
- **The camera** is read through Media Foundation (`camera_mf.rs`), at the
  largest size up to 1280 wide the camera gives itself, converted to NV12 by
  Windows and then to I420. Audio and screen sharing are WebRTC's own
  Windows modules, as on Linux. `cargo run --example cameras` lists the
  cameras and reads the first for three seconds, without a window.
- **Logs.** A Windows app has no terminal, so `ROOM_LOG=<file>` writes what
  the app and LiveKit log there (`ROOM_LOG_LEVEL`: error, warn, info,
  debug); without it nothing is logged. It works on Linux too.
- **Testing over ssh** goes through `dev/windows.sh`: `sync`, `ffmpeg`,
  `build` and `msi`, then `run` (the built app, or an installed one,
  logging), `shot FILE`, `click X,Y`,
  `keys enter`, `text WORDS` and `log`. An ssh session has no screen, so
  what touches the app runs in the signed-in session as a scheduled task
  (`dev/windows/`), with no console window over the app.
