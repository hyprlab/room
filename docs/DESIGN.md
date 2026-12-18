# Design system

The web interface's look is the Hyprlab UI kit (below): Inter everywhere, true
neutral greys and one accent color, Room's yellow, spent sparingly. Room wears
the kit's dark theme only. The kit's stylesheets come first, then Room's own in
`static/css/`, which hold only what Room adds, in this order: `tokens` (Room's
logo color and its lifted surface), `base` (the logo, arriving), `layout` (the search box), `records`, `overlays` (scrolling dialog
bodies), `settings` (the admin's forms and the About section), `pages` (the
sign-in extras), `signin` and `portal` (Room's pages). A meeting loads its
`meeting*` sheets instead of `records`, `pages`, `signin` and `portal`. Each
file's rules may override the ones before it. Icons are inline SVG, drawn by
`{{ icon("name") }}` from `icons.py`.

The desktop app keeps GNOME's dark greys (libadwaita's, as Hylki wears them);
the web's are the kit's charcoal. That difference is deliberate (2026-12-17),
and the only one in looks between the two. About is the kit's on both: the
wordmark, the version, the license and who built it, updates and the links
to what's new, the source and issues.

## Principles

- **The accent is scarce.** It marks the brand, new items, and the active
  state (the current nav row, chip, focused field). Used anywhere else it
  stops meaning anything.
- **Surfaces carry the hierarchy**, not borders and shadows: `--bg` for the
  page, `--panel` for the sidebar and quiet containers, `--surface` for cards
  and dialogs, `--field` for inputs.
- **Motion explains where something went.** The sheet rises in from below and
  leaves through the top, toward the toast that confirms what happened.
  Menus fade in beside what opened them, nothing pops in or out. Every
  animation is off under `prefers-reduced-motion`.
- **Nothing shifts.** List rows keep their grid cells when a marker hides; the
  settings window keeps its size between sections; the scrollbar gutter is
  reserved so opening a dialog doesn't move the page.
- **Self-contained.** Inter is embedded, icons are inline SVG, and nothing is
  loaded from a CDN. Turnstile, when enabled, is the only third-party request.

## The UI kit

The web interface's look is the Hyprlab UI kit, shared by every Hyprlab app:
the tokens, the type, the controls, the shell and sidebar, the dialogs and
toasts, the settings window, and the sign-in, setup and error pages. It lives
in `room/static/ui/` and `room/templates/ui/`, copied from Hyprapp
(hyprlab/hyprapp) by `tools/ui-kit.py sync` there, and is never edited here:
`tests/test_ui_kit.py` fails when a copy no longer matches `kit.json`. Its
reference, with every token and component, is Hyprapp's `docs/DESIGN.md`,
"The UI kit". The check of code shape skips it, since it is checked in
Hyprapp.

`templates/base.html` links the kit's stylesheets first and Room's after them.
Every kit rule is in the `kit` cascade layer, so a rule of Room's always wins.
Room keeps its own scripts and markup, on the kit's class names, so the kit's
scripts and templates are unused here for now.

Room is dark only: `base.html` sets `data-theme="dark"` on `<html>` for good,
and there is no theme switch or Appearance section. Every color is the kit's
dark theme, the accent included, which is Room's yellow (`#F7DF1E`, near-black
text on it). Room's own tokens are few: `--logo`, the logo's color, and
`--lift`, a surface lifted over a card (a chat bubble, a reaction); a meeting
adds `--stage`, `--tile` and `--tile-line` on the kit's surfaces, and its
`--leave` and `--live` reds. Room's identity is its logo: to change it, replace
`static/img/logo-dark.svg`, and `logo-light.svg`, which only the README shows,
on GitHub's light pages, the inline copy in `templates/partials/logo.html`
(colored by `--logo`), the app icon `static/img/favicon.png` (and
`favicon-32.png`, made from it), `apple-touch-icon.png`, which iOS rounds
itself so it has no transparent corners, and `og.jpg`, the 1200 by 768 card a
pasted link shows.

## Room's own components

| Class | What it is |
| --- | --- |
| `.logo`, `.logo--about` | Room's wordmark, in `--logo`; in About it stands for the kit's mark and name |
| `.modal-body--scroll` | A dialog body that scrolls on its own |
| `.seg--full`, `.seg--quiet` | A segmented control across its container, and one with a grey choice |
| `.adduser`, `.inst-grid`, `.ts-*`, `.mail-*` | The admin's forms: adding a user, the instance settings, Turnstile and email |
| `.signin`, `.signin-card`, `.signin-side`, `.signin-warp` | Sign-in and sign-up, in Room's own look from before the kit (centered, uppercase labels, a card on narrow screens): the form beside the accent panel of listed meetings on a wide screen, and the way in, a WebGL tunnel of video tiles (`signin-warp.js`), kept but off (`WAY_IN` in `signin.js`) |
| `.home`, `.side-join`, `.poll-q`, `.form-grid` | Home's actions, joining from the sidebar, a poll's questions, and two fields a row |
| `.mtg-page`, `.pj-*`, `.mset` and the `meeting*` sheets | A meeting: the pre-join card, the stage, tiles, bar, panels, chat, theater, cinema and board |

## Interface rules

- **Everyone can use it.** Every control has a name a screen reader can read
  (visible text, or `aria-label` on an icon button), and every field a label;
  a placeholder is not one. Anything tapped on a phone gets at least 24 px.
- **Errors are shown; success mostly isn't.** A failed action always says what
  went wrong, in a sentence, as an inline form error or an error toast. A
  success toast is for actions whose result is not already visible (a saved
  preference, a deleted record with Undo), not for every click.
- **Undo instead of "Are you sure?"** for anything recoverable. A confirmation
  dialog is kept for what can't be undone: deleting an account.
- **Optimistic, then honest.** A toggle updates at once and rolls back with an
  error toast if the server refuses.
- **Every screen has a URL.** Filters, sort, view and the open record are query
  parameters.
- **A reload keeps your place.** Refreshing brings back the dialog that was
  open, as it was: the settings section and its scroll, a half-typed record,
  the search query. Every `<dialog>` gets this by default (one with nothing to
  remember simply reopens); `data-restore="off"` opts one out, and a dialog
  with state registers `remember(id, {save, restore})` from `restore.js` in
  its module. Only a reload restores; arriving at the page any other way
  starts clean.
- **Keyboard first.** Every action in the sheet has a key, the palette opens
  from anywhere, and focus is always visible (`:focus-visible` draws the
  accent outline).
- **Phones get the same app.** Under 900px the sidebar becomes a drawer; under
  700px settings goes full screen as a list of sections, each opening with a
  Back button (Escape goes back too); under 560px the view switch moves into
  settings.
- **American spelling** in everything the interface says.
