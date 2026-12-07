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
