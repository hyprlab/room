# Documentation

Installing, configuring and running Room.

## Installing

Room is three containers on one computer: the app, the media server
([LiveKit](https://livekit.io)) and the HTTPS front door
([Caddy](https://caddyserver.com)). Browsers only allow the camera and
microphone on HTTPS, so people join at `https://<address>:8443`.

```sh
mkdir room && cd room
curl -O https://raw.githubusercontent.com/hyprlab/room/main/docker-compose.yml
# This computer's address on the network, as the others reach it:
printf 'ROOM_HOST=192.168.1.20\nROOM_HOST_IP=192.168.1.20\n' > .env
docker compose up -d
```

Open `https://<ROOM_HOST>:8443`. The first visit opens the setup wizard,
which creates the admin account. There is no default account or password.
On this computer itself, `http://localhost:8104` also works without a
certificate, because browsers treat `localhost` as secure.

From a clone of the repository, `docker compose up -d --build` builds the
app's image from source instead: `docker-compose.override.yml` is picked up
automatically.

## Joining a meeting

Nobody needs an account to join. A host signs in, starts or schedules a
meeting and shares its link, which carries the meeting ID and passcode. The
link opens a page with a camera and microphone preview and a name field;
one click joins. The name is remembered in that browser, and "Join straight
away next time" skips the preview.

Every meeting is end-to-end encrypted ([SECURITY.md](SECURITY.md#end-to-end-encryption)).
A browser joins only over HTTPS, which Caddy gives every install, and only
a current Chrome, Edge, Firefox or Safari; older Room apps are asked to
update. Recordings are saved on the recording person's computer, and the
meeting's report has attendance and polls but not the chat or transcript.

A host can also tick "Show on the sign-in page" when scheduling. On a wide
screen the sign-in page lists those meetings for the next 14 days, beside
the form, with their topic, time and a Join button. Anyone who opens the
page can see them, so leave it off for private meetings; the passcode and
the waiting room still apply to whoever joins from there.

Signed-in hosts get the portal: instant meetings, scheduling (repeating
meetings, a calendar file, the invitation text), meetings with no set time
that are always available on the same link, a personal meeting room with
its own permanent ID, recordings made before meetings were encrypted, and
reports of who attended. Admins
also get the dashboard of live meetings and user management.

## Theaters

A theater is a meeting for watching something together. Start one from
Home, New theater, or tick "Theater" in the schedule form. It opens with the
picture large, chat beside it, and under it only the people who are on:
those with a camera or an open microphone, and the hosts. Everyone joins
muted with their camera off and only hosts can show something; the host
changes any of that in Security, as in any meeting.

The host plays a video file from their own computer: Play a video file
before the show, or Share, Play a video file. The file plays in the host's
browser and goes out as it plays, at its own frame rate up to 60 a second;
nothing is uploaded. Chrome, Edge and Firefox can do this, with any file the
browser plays (MP4 with H.264 and WebM play everywhere). The host's player
pauses, plays and seeks for everyone; its volume is the host's own. Its
quality, Maximum, High or Standard, sets how much it may send: about 10
Mbit/s for 1080p at High. A screen shared in a theater goes at up to 60
frames a second too, smooth rather than sharp.

Everyone else sees where the film is, sets its volume apart from people's
voices, and picks the picture's quality: Auto, or one of the smaller copies
sent for slower connections. Reactions rain down the picture with the name
of whoever sent them.

In full screen, in the browser and the desktop app alike, the film fills
the screen. The top bar comes down while the pointer is at the top and the
toolbar comes up near the bottom; the top bar's button keeps both on screen.
The sidebar, Chat and Participants, floats over the film on a background as
solid as its settings say, or sits beside the film on black. Its own button
slides it away; pointing at the right edge brings it back, and a private
message shows it for a moment. View shows the film alone, the film with
everyone in a strip under it, or everyone in Speaker or Gallery instead,
and the toolbar's Film controls keeps the film's controls over it.

The desktop app plays files too, with nothing else to install: it carries
its own [FFmpeg](https://ffmpeg.org). Its film volume and the host's own
volume work as in the browser, and echo cancellation still hears the film,
so someone talking over it with speakers on doesn't send it back.

## HTTPS and certificates

With no other settings, Caddy signs a certificate itself. Each browser warns
once ("not private" or "not secure"); choose to continue and the meeting
works. To stop the warning on a computer you manage, trust Caddy's root
certificate:

```sh
docker cp room-caddy:/data/caddy/pki/authorities/local/root.crt room-root.crt
```

and add `room-root.crt` to that computer's trusted certificates (on a phone,
install it as a profile).

With a domain name pointing at this computer, Caddy gets a free Let's
Encrypt certificate instead, and nobody sees a warning. Ports 80 and 443 must
reach this computer:

```sh
ROOM_HOST=meet.example.com
ROOM_TLS=you@example.com
ROOM_HTTPS_PORT=443
ROOM_HTTP_PORT=80
```

## Network and ports

| Port | Protocol | What uses it |
| --- | --- | --- |
| `8443` (`ROOM_HTTPS_PORT`) | TCP | The site and the media server's signaling, through Caddy |
| `7882` | UDP | Audio and video. The one that matters most |
| `7881` | TCP | Audio and video when UDP is blocked |
| `7880` | TCP | The media server's signaling for `http://localhost` |
| `8104` (`ROOM_PORT`) | TCP | The app over plain HTTP, for this computer and a proxy of your own |

On a LAN, allow `8443/tcp`, `7881/tcp` and `7882/udp` through this
computer's firewall, for example:

```sh
sudo ufw allow 8443/tcp && sudo ufw allow 7881/tcp && sudo ufw allow 7882/udp
```

### From the internet

1. Forward `8443/tcp` (or `443`), `7881/tcp` and `7882/udp` on the router to
   this computer.
2. Set `ROOM_PUBLIC=1`, so the media server finds and offers its public
   address, and set `ROOM_HOST` to the domain or public address people use.
3. Run `docker compose up -d`.

The site can also be published through Cloudflare Tunnel (point the tunnel
at `https://localhost:8443`), but audio and video can't go through a tunnel:
the media ports still have to be forwarded, with `ROOM_PUBLIC=1`.

## Capacity

The media server forwards each camera only to the people looking at it, at
the size they see it: each camera sends three sizes, and a 25-tile gallery
gets the smallest. Video for people on another gallery page is paused at the
server.

On the development machine (4 cores, 16 GB), a load test with 50 cameras
publishing and 50 viewers each watching a 25-person gallery forwarded
200 Mbit/s with no measurable packet loss, using about one core.

| Each person needs | Download | Upload |
| --- | --- | --- |
| Gallery of 25 | about 4 Mbit/s | 0.5 Mbit/s (1.5 with HD on) |
| Speaker view | about 1.5 Mbit/s | the same |

The hosting computer needs the sum: about 200 Mbit/s out when 50 people all
watch a full gallery, a quarter of that in speaker view. A theater's film
goes to everyone at the quality their window and connection take: at High,
1080p is about 10 Mbit/s each, so 20 people watching in full need about
200 Mbit/s. That is easy on a
LAN; over the internet, the hosting connection's upload decides how many
people can watch a full gallery at once.

## Configuration

Everything is optional except `ROOM_HOST`, which other computers need. Put
values in a `.env` file next to `docker-compose.yml` (`.env.example` lists
them all), then run `docker compose up -d` to apply.

| Variable | Default | What it does |
| --- | --- | --- |
| `ROOM_HOST` | `localhost` | The name or address people join at; the certificate is made for it |
| `ROOM_HOST_IP` | empty | The address the media server offers browsers. Empty offers every address the computer has |
| `ROOM_PUBLIC` | `0` | `1` when people join over the internet: the media server finds its public address |
| `ROOM_TLS` | `internal` | `internal` for Caddy's own certificate, or an email address for Let's Encrypt |
| `ROOM_HTTPS_PORT`, `ROOM_HTTP_PORT` | `8443`, `8180` | Caddy's ports on this computer |
| `ROOM_PORT` | `8104` | The app's plain HTTP port |
| `MAX_PARTICIPANTS` | `50` | The most people in one meeting, the default for new meetings |
| `MAX_UPLOAD_MB` | `2048` | The largest file shared in chat |
| `IMAGE_TAG` | `beta` | The app image: `beta`, or a version to pin; `latest` for stable once there is one |
| `APP_NAME` | `Room` | What the app calls itself |
| `APP_TAGLINE` | `Self-hosted video meetings` | The line under the name on the sign-in page and the pages' description for link previews |
| `SECRET_KEY` | generated | Signs sessions. If unset, one is generated and kept in the volume. The sign-in cookies are named after it so that other apps at the same address don't sign this one out |
| `LIVEKIT_API_KEY`, `LIVEKIT_API_SECRET` | generated | The key pair media tokens are signed with; written into the media server's config |
| `SESSION_COOKIE_SECURE` | `0` | `1` sends the session cookie over HTTPS only (then `http://localhost:8104` can't sign in) |
| `TRUST_PROXY` | `1` | How many reverse proxies are in front; Caddy is one |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | empty | Cloudflare Turnstile keys; see [Turnstile](#turnstile). Usually set in the app instead |
| `ALLOW_REGISTRATION` | `1` | Whether anyone can create an account. Guests never need one |
| `WORKER_MINUTES` | `5` | How often meetings everyone has left are closed; `0` turns it off |
| `DATA_DIR` | `/data` | Where the database, recordings and shared files live inside the container |

`ALLOW_REGISTRATION`, `MAX_PARTICIPANTS` and the Turnstile keys are only
defaults for a fresh install. Once they are changed in Settings (under Server:
General or Security), what is saved there wins.

## Turnstile

[Cloudflare Turnstile](https://www.cloudflare.com/products/turnstile/) puts a
challenge on the sign-in and sign-up pages, which stops most automated
password guessing and sign-up spam. It is off until an admin turns it on.

1. In the [Cloudflare dashboard](https://dash.cloudflare.com/?to=/:account/turnstile),
   add a widget and list the hostname the app is reached on (for example
   `app.example.com`, or the server's address on a LAN).
2. In the app, open Settings > Security, paste the site key and the secret key,
   and press **Verify and turn on**.
3. Complete the challenge that appears. The keys are saved only if Cloudflare
   accepts the answer, which proves they belong together and work on this
   hostname, so a wrong key can't lock anyone out.

To change keys, do the same again; leave the secret empty to keep the saved
one. **Turn off** removes the challenge at once and keeps the keys. The secret
is stored in the database and never sent to the browser.

If sign-in becomes impossible anyway (the widget's hostname list was changed,
or Cloudflare is unreachable), turn it off from the server:

```sh
docker exec room flask turnstile off
```

The `TURNSTILE_*` variables still work, as a fresh-install default: with both
set and nothing saved in the app, Turnstile is on with those keys. Turning it
off in Settings overrides them.

For testing, Cloudflare publishes
[dummy keys](https://developers.cloudflare.com/turnstile/troubleshooting/testing/)
that always pass: site key `1x00000000000000000000AA`, secret
`1x0000000000000000000000000000000AA`.

## Email

Room sends email for one thing: a link that sets a forgotten password. It
is off until an admin sets a mail server in Settings > Email (on the web, or
in the desktop app under Server): its address and port, how to reach it
(STARTTLS, usually port 587; TLS, usually 465; or none, for a relay on the
same network), the address mail comes from, and a username and password if
it asks for them. **Send a test message** sends one to you.

With one set, the sign-in page (and the desktop app's) shows **Forgot your
password?**. The link it emails works once, within an hour, and setting the
new password signs the account out everywhere. Links point at the address
the settings were saved from, so save them from the address people use. An
empty server turns email off. A message that can't be sent is logged
(`docker logs room`), with what the mail server said.

## Channels

Room has only betas until its first stable release, 1.0.0, so
`IMAGE_TAG=beta` is the default: builds published whenever the maintainer
asks, which can break things; back up first. `IMAGE_TAG=1.0.0-beta.1` pins
a version. Once 1.0.0 ships, `latest` follows the stable releases, and
switching back from beta to `latest` works as long as the beta did not run
a migration the stable can't read, which the changelog says.

## Behind a reverse proxy

Behind Cloudflare Tunnel, Caddy, Traefik or nginx, set `TRUST_PROXY` to the
number of proxies in front, usually `1`. The app then takes the client's
address and the scheme from the `X-Forwarded-*` headers, which the sign-in
throttle and redirects need. Setting it higher than the real number lets a
client forge its address. With HTTPS at the proxy, also set
`SESSION_COOKIE_SECURE=1`.

## Updating

```sh
docker compose pull && docker compose up -d
```

Migrations run by themselves at startup. A MAJOR version (`2.0.0`) means an
existing install needs something done by hand; the changelog says what.

## Backups

Everything is in the `room-data` volume: the SQLite database, the generated
keys, recordings (`/data/recordings`) and files shared in chat
(`/data/uploads`).
For a consistent copy while the app runs:

```sh
docker exec room flask backup /data/backup-$(date +%F).db
docker cp room:/data/backup-$(date +%F).db .
```

`flask backup` uses SQLite's online backup API; copying the `.db` file by hand
while the app writes can produce a torn copy. To restore, stop the container,
replace `room.db` in the volume (and remove any `-wal` and `-shm` files
beside it), and start it again.

## Commands

Run inside the container:

| Command | What it does |
| --- | --- |
| `flask create-user EMAIL [--admin] [--name NAME]` | Create an account; asks for the password |
| `flask reset-password EMAIL` | Set a new password; the way back in for a locked-out admin |
| `flask backup PATH` | Write a consistent copy of the database |
| `flask turnstile status`, `flask turnstile off` | Show whether Turnstile is on; turn it off when nobody can sign in |

```sh
docker exec -it room flask reset-password you@example.com
```

## Health

`GET /healthz` answers `{"ok": true, "version": "..."}` once the app can reach
its database, without signing in. The image's `HEALTHCHECK` uses it, so
`docker ps` shows the container as healthy or not.

## Keyboard

In a meeting:

| Key | What it does |
| --- | --- |
| Alt+A | Mute or unmute |
| Alt+V | Start or stop video |
| Alt+S | Share the screen |
| Alt+H, Alt+U | Chat, participants |
| Alt+Y | Raise or lower your hand |
| Alt+R | Record |
| Alt+W | Whiteboard |
| Alt+C | Captions |
| Alt+F | Full screen |
| Alt+Q | Leave |
| Space (hold) | Talk while muted |
| Esc | Close a dialog, menu or panel |

## Troubleshooting

**"Open this meeting over HTTPS to use your camera and microphone."** The
page was opened over plain HTTP from another computer. Use
`https://<ROOM_HOST>:8443`.

**Everyone connects but sees no video, or the meeting keeps reconnecting.**
The media ports don't reach this computer. Check the firewall for
`7882/udp` and `7881/tcp`, and that `ROOM_HOST_IP` is the address the others
reach. From the internet, check the port forwarding and `ROOM_PUBLIC=1`.

**"The media server can't be reached."** The `room-livekit` container isn't
running: `docker compose logs livekit`. It starts once the app is healthy and
reads the config the app writes to `/data/livekit.yaml`; another program on
ports 7880 to 7882 stops it from starting.

**No sound until a click.** Browsers block sound on a page nobody has
clicked; the meeting shows a button to turn it on.

**"Your session expired. Reload the page and try again."** The CSRF token no
longer matches, usually because the secret key changed (a new `SECRET_KEY`, or
a lost volume) or the session cookie was cleared. Reload.

**Signed out on every restart.** `SECRET_KEY` is unset and the volume is not
persistent, so a new key is generated each time. Keep the volume, or set
`SECRET_KEY`.

**"Too many attempts."** Eight failed sign-ins for one account from one
address lock that pair out for fifteen minutes. Restarting the container
clears it. Behind a proxy without `TRUST_PROXY`, every client shares the
proxy's address.

**The challenge on the sign-in page fails for everyone.** The Turnstile
widget no longer lists the hostname the app is reached on. Run
`docker exec room flask turnstile off`, fix the hostname list in the
Cloudflare dashboard, then turn it back on in Settings > Security.

**The container stays unhealthy.** `docker compose logs` shows why. The usual
cause is a volume the container user (uid 1000) can't write to.
