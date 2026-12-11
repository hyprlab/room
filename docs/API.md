# The API

What the Room apps use to talk to a server. The desktop app is the first
([DESKTOP.md](DESKTOP.md)); it speaks to the server as the web pages do, so
most of what it calls is the same JSON the pages call. This page lists the
calls an app needs and the rules they share.

## Rules

- **Cookies.** An app keeps the server's cookies as a browser does: the
  session cookie (which holds the CSRF token and, for a guest, the key that
  ties them to their place in a meeting) and the remember-me cookie that
  keeps an account signed in.
- **CSRF.** Every POST carries the session's token in an `X-CSRF` header.
  `GET /api/v1/hello` returns it. A POST refused with "Your session expired"
  is retried once after asking `hello` again.
- **JSON.** Requests send `Accept: application/json`; errors come back as
  `{"error": "..."}` with a status, written for a person, and an app shows
  them as they are.
- **Times** are UTC in ISO 8601 with a `Z`.

## The account and the portal

| Call | What it does |
| --- | --- |
| `GET /api/v1/hello` | `app` ("room"), the server's `name` and `version`, the `csrf` token, `me` (or null; `temporaryPassword` true while it must choose its own, when every call but `/account/password` and signing out is refused with 403), whether `registration` is open, `setup` (true before the first account exists), and `resets` (whether it emails a link to set a forgotten password) |
| `GET /api/v1/listed` | The meetings hosts chose to show on the sign-in page, the next 14 days (`topic`, `code`, `start`, `duration`, `live`); no account needed |
| `POST /api/v1/sign-in` | `{email, password}`: signs in, remembered; answers `{me, csrf}`. Counted by the same throttle as the sign-in page |
| `POST /api/v1/sign-up` | `{name, email, password}`, while registration is open. A server with Turnstile on sends people to its website instead |
| `POST /api/v1/forgot` | `{email}`: emails a link that sets a new password, if the address has an account; `message` says so either way. 409 when the server sends no email; throttled per address |
| `POST /api/v1/sign-out` | Signs out |
| `GET /api/v1/home` | What Home shows: `me`, `live` (every meeting in progress on the server: `meetingId`, `topic`, `code`, `host`, `started`, `present`, `theater`, `mine`, and `passcode` only where `mine`), `upcoming` (the next seven days, each with `at`), `anytime`, and the `personal` room |
| `GET /api/v1/meetings?tab=` | `upcoming`, `anytime`, `personal` (as `meetings`, with the account's `hostKey`) or `previous` (as `sessions`) |
| `GET /api/v1/meetings/<id>` | One of the account's meetings, as its page shows it: the `meeting` and its `past` sessions (each with `running`) |
| `GET /api/v1/sessions/<id>` | A session's report: the `session` (with `running`), the `people` who attended (`name`, `account`, `role`, `joined`, `left`, `seconds`), its `polls` with their results, `recordings` from before encryption, and the attendance `csv` |
| `GET /api/v1/recordings` | The recordings this account may watch, each with its `url` |
| `GET /api/v1/settings` | What the settings window shows: the `account`, the meeting `defaults` (and `theaterOptions`, what a theater starts with), the `prefs`, their labels, the `timezones`, and for admins `admin` (registration, the server's numbers, users, Turnstile, `mail`: the mail server, its password only as `hasPassword`, and `newPassword`, a strong one for the next user added; `GET /admin/password` makes another). `POST /admin/users` takes `{name, username, password, is_admin, temporary, send_details}`; with `send_details` it emails the new account its sign-in details and answers `emailed`, or a `warning` when the mail did not go out. Changes are posted to the web app's own routes: `/settings`, `/account/password`, `/account/host-key`, `/account/avatar` (a form with `avatar`), `/admin/...` |
| `GET /api/v1/server` | Admins only: the dashboard, as Settings, Server, Overview shows it: the server's `version`, its `totals` (users, meetings, sessions this week, minutes, recordings and uploads in bytes) and the meetings `live` now (id, topic, code, host, started, present). `POST /dashboard/sessions/<id>/end` ends one |
| `POST /meetings` | A new meeting: `{instant: true}` to start one now, or the schedule form's fields; with `theater: true`, a theater. A meeting's JSON says `theater` |
| `POST /meetings/<id>/delete` | Deletes one |
| `GET /meetings/<id>/invitation` | The invitation, as plain text |

## A meeting

| Call | What it does |
| --- | --- |
| `GET /api/v1/m/<code>` | What the meeting page is given: topic, host, whether a passcode is needed, whether this person owns it, and LiveKit's `signalPort` |
| `POST /api/m/<code>/join` | `{name, pwd, e2ee: 1}`: `state` is `in` (with the LiveKit `token`), `waiting`, or `wait_host`. Without `e2ee: 1` the answer is 426: the app is too old to encrypt |
| `GET /api/m/<code>/lobby` | Asked every few seconds while waiting |
| `GET /api/m/<code>/token` | A new token, after a move to or from a breakout room |
| `POST /api/m/<code>/presence` | `{here: true}` once connected, `false` on the way out |
| `POST /api/m/<code>/do` | `{action, ...}`: a raised hand, renaming, and the host's controls (control.py, moderation.py) |
| `GET`, `POST /api/m/<code>/chat` | The meeting's chat. A body is sealed end to end, `e2ee1.<s or p>.<key index>.<nonce>.<ciphertext>`; anything else is refused with 426 |
| `POST /api/m/<code>/e2ee` | `{pub}`: my public key, shown to the room as my `e2ee` attribute |
| `POST /api/m/<code>/e2ee/keys` | `{n, pub, keys: [{to, key}]}`: my media key at index `n`, sealed for each person; each gets theirs as an `e2ee-key` message on topic `room` |
| `POST /api/m/<code>/recording` | `{on}`: I started or stopped recording on my computer, which everyone sees |

LiveKit's signaling is at `wss://<host>` behind HTTPS, where Caddy passes
it on, and at `ws://<host>:<signalPort>` otherwise. Media and data in the
room are end-to-end encrypted with LiveKit's per-participant keys
([SECURITY.md](SECURITY.md#end-to-end-encryption) has the exchange, which an
app must follow byte for byte). Once in the room, the
server's messages arrive as data on topic `room` and the room's metadata
holds the meeting's state ([ARCHITECTURE.md](ARCHITECTURE.md#meetings-and-media)).
