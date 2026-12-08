# Security

## Reporting a problem

Report security problems privately, through GitHub's
[private vulnerability reporting](https://github.com/hyprlab/room/security/advisories/new)
(Security, then "Report a vulnerability"), or by email to
hyprlab@proton.me. Please don't open a public issue.

Expect a reply within a week. A fix ships as an urgent patch release
([RELEASING.md](RELEASING.md#urgent-patches)), the reporter is credited in the
changelog unless they ask not to be, and an embargo the reporter proposes is
respected, ending when the fixed release ships. Serious issues get a GitHub
Security Advisory, and a CVE where one is warranted.

Only the latest stable release receives security fixes.

## What the app defends against

| Threat | Defense |
| --- | --- |
| Cross-site request forgery | A per-session token on every POST, PUT, PATCH and DELETE, compared in constant time |
| Cross-site scripting | Jinja autoescaping; user text rendered with `textContent` in JavaScript; foreign HTML through an allowlist sanitizer |
| Clickjacking | `X-Frame-Options: DENY` |
| Password guessing | Salted hashes (Werkzeug's scrypt/pbkdf2); a throttle of eight failures per account and address per fifteen minutes; optional Cloudflare Turnstile, turned on in Settings > Security only after a challenge passes with the new keys |
| Stolen reset links | A link to set a forgotten password works once and for an hour: it is signed with the secret key and carries a stamp of the password. Its address is the one the admin saved the mail server from, never the one a request came in on. Asking for a link answers the same whether or not the account exists, and is throttled per address |
| Open redirects | The post-sign-in `next` must be a same-site path |
| Session theft | `HttpOnly` and `SameSite=Lax` cookies; `Secure` with `SESSION_COOKIE_SECURE=1`; sign-in ids carry a stamp of the password, so changing or resetting it ends every other session and remember-me cookie of the account |
| Reading other accounts' data | Every record route checks ownership and answers 404, not 403 |
| A default password | There is none: the first account is created in the setup wizard. The password an admin gives a new account is made by `secrets` (16 characters, about 92 bits); marked temporary, it opens nothing but the page that replaces it |
| Stale pages | HTML is served `no-store` |
| Running as root | The container runs as an unprivileged user |

## End-to-end encryption

Every meeting is end-to-end encrypted, and there is no way to turn it off.
What people say, show and write is sealed on their own computer and opened
only on the computers of the others in the meeting. The server, the media
server (LiveKit) and anyone with the volume or the network in between hold
only what they can't open.

**How the keys travel.** Each browser or app in a meeting makes a P-256 key
pair, and a random 32-byte media key of its own. The server shows each
person's public key to the room (a LiveKit attribute, `e2ee`). Each person
seals their media key for each other person with AES-256-GCM, under a key
derived with HKDF-SHA-256 from the ECDH secret the two of them share, and
the server passes the sealed keys on (`e2ee.py`) without being able to open
them. LiveKit encrypts each audio and video frame and each data message
(reactions, captions, the whiteboard, film progress) with the sender's
media key (SFrame-style AES-GCM, keys derived with PBKDF2). When someone
leaves or is removed, everyone still in the meeting makes a new media key
and hands it out, so the one who left can't follow what comes next.

**Chat and files.** A message is sealed before it is sent: to everyone or
the hosts with a key derived from the sender's media key, privately with
the key the two people share. A file is sealed with a key of its own, which
travels inside the sealed message with the file's name and type. The server
keeps sealed messages and files so people who join late see the chat's
place in the meeting, but they can read only what was sealed with keys they
were given: messages from before they joined stay sealed to them.

**Recordings, captions and transcripts** never reach the server. A recording
is written to a file on the recording person's computer. Captions are made
on each speaker's computer by speech recognition that runs there; a browser
without one (it would send the audio to a cloud service) makes no captions.
Each person's transcript stays in their own window until they save it.

**The security code.** The meeting's information shows a code made from
everyone's public keys. Everyone in the meeting sees the same code unless
someone (the server, say) handed different people different keys to listen
in; comparing it aloud catches that.

**What the server still sees.** Who is in a meeting and their names, the
meeting's topic, schedule and settings, who is speaking (LiveKit's audio
levels), raised hands and feedback, which emoji are put on chat messages,
the size and time of sealed messages and files, polls and their answers,
and that someone is recording.

**Trusting the page.** A browser runs the meeting page the server gives it,
so someone who controls the server could serve a page that leaks the keys.
Encryption protects against the media server, the data on disk and the
network in any case; against the server itself it holds fully in the
desktop app, whose code doesn't come from the server, and in a browser for
as long as the page served is Room's own. The security code still shows a
key swapped on the way.

A browser joins only from a secure page (HTTPS) and only where it can
encrypt each frame: current Chrome, Edge, Firefox and Safari. A client too
old to encrypt is refused at the door.

## Out of scope

- Without a mail server set in Settings > Email there is no self-service
  password reset; an admin resets passwords in Settings, or with
  `flask reset-password`.
- The SMTP password is stored in the database unencrypted, like the Turnstile
  secret; it is never sent to a browser or an app.
- There is no two-factor authentication yet.
- TLS is the reverse proxy's job.
- The in-memory sign-in throttle resets when the container restarts.
- The Turnstile secret is stored in the database unencrypted, like every other
  setting; whoever can read the volume can read it. It is never sent to a
  browser.
