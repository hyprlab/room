# Design system

The interface comes from Hyprfeed's "electric editorial" design: Inter
everywhere, one theme, dark, in GNOME's dark greys (libadwaita's, as Hylki wears them) of the `#222226` family
(the page darkest, the sidebar and a meeting's bars a step lighter, cards and
menus a step more), and one accent color, yellow, spent sparingly: hover and
selection are neutral. It is
hand-written in the stylesheets in `static/css/`, linked in a fixed order:
`tokens` (the fonts and every token), `base` (the reset, type, icons and
controls), `layout` (the shell), `records`, `overlays` (dialogs, the palette,
the sheet, toasts), `settings` and `pages` (sign-in, setup, errors). Each
file's rules may override the ones before it. Icons are inline SVG, drawn by
`{{ icon("name") }}` from `icons.py`.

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
- **Few dividing lines.** Regions are told apart by their shade and spacing;
  a rule appears only inside a menu, between its groups.
- **Nothing shifts.** List rows keep their grid cells when a marker hides; the
  settings window keeps its size between sections; the scrollbar gutter is
  reserved so opening a dialog doesn't move the page.
- **Self-contained.** Inter is embedded, icons are inline SVG, and nothing is
  loaded from a CDN. Turnstile, when enabled, is the only third-party request.

## Tokens

Set on `:root`. Room has one theme, dark; there is no light theme to keep
in step.

| Token | Use |
| --- | --- |
| `--accent`, `--accent-ink`, `--accent-glow` | The brand color, text on it, and its glow. The only brand values in the file. |
| `--bg`, `--panel`, `--surface`, `--field` | The four surface levels, GNOME's greys: the page, the sidebar and bars, cards and menus, text boxes |
| `--raised` | A surface under the pointer, opaque |
| `--ink`, `--muted`, `--faint` | Text: primary, secondary, tertiary. Each reads at 4.5:1 or better (WCAG AA) on every surface; a new shade must too |
| `--line`, `--line-strong` | Rules and borders |
| `--wash` | A neutral light at low opacity: quiet active backgrounds |
| `--selected`, `--hover` | The chosen row in the sidebar, settings and search, and a row under the pointer: neutral, never the accent, which over grey reads as olive |
| `--scrim` | Behind dialogs and the mobile sidebar |
| `--danger` | Destructive actions and errors, light enough to read at 4.5:1 |
| `--radius`, `--radius-sm` | 14px for cards and panels, 10px for controls |
| `--shadow-1`, `--shadow-2` | Resting and raised |
| `--sidebar-w`, `--topbar-h` | Shell dimensions |

To rebrand, change the accent tokens in `tokens.css`: `--accent`,
`--accent-ink` and `--accent-glow`. Then replace the logo: `static/img/logo-dark.svg`, and
`logo-light.svg`, which only the README shows, on GitHub's light pages, the
inline copy in `templates/partials/logo.html` (colored by
`--logo`), the app icon `static/img/favicon.png` (and `favicon-32.png`, made
from it), `apple-touch-icon.png`, which iOS rounds itself so it has no
transparent corners, and `og.jpg`, the 1200 by 768 card a pasted link shows.

## Type

Inter Variable, 15px body at 1.55. Headings use heavy weights (750 to 850)
with negative tracking (-0.02em to -0.035em). Labels are 11px, 650 to 700
weight, uppercase, tracked +0.07em to +0.09em, in `--muted` or `--faint`.
Long-form text uses `.prose` at 16.5px and 1.72.

## Components

| Class | What it is |
| --- | --- |
| `.btn` + `--primary`, `--ghost`, `--danger`, `--block`, `--xs` | Buttons. One primary per view. |
| `.iconbtn` + `--sm`, `--danger`, `.is-busy` | Square icon buttons; `.is-busy` spins the icon |
| `.field`, `.field-label`, `.check`, `.hint`, `.form-error` | Form parts |
| `.seg` | Segmented control over radio inputs, the chosen one in the accent |
| `.chip`, `.chip--muted`, `.count`, `.count--accent`, `.title-chip` | Small labels and counters |
| `.shell`, `.sidebar`, `.sidebar-head/-scroll/-foot` | The layout. The head and foot stay pinned; only the middle scrolls. |
| `.navitem`, `.sidebar-label`, `.sidelist`, `.sideitem` | Sidebar rows. `.is-active` adds the `--selected` pill and a short rounded accent bar just outside its left edge. |
| `.topbar`, `.context-title`, `.topbar-actions` | The sticky, blurred bar over the content |
| `.searchpill`, `.viewswitch`, `.menu`/`.menubtn`/`.menupop`/`.menuopt` | Topbar controls |
| `.card`, `.row`, `.kicker`, `.new-dot`, `.pinbtn`, `.is-done` | Records as cards or list rows |
| `.empty`, `.pager`, `.pager-end` | Empty states and paging |
| `.modal`, `.modal--wide`, `.modal-head`, `.modal-body` | Dialogs, built on `<dialog>` |
| `.settings`, `.settings-nav`, `.settings-navitem`, `.settings-head`, `.settings-pane` | The settings window: a rail of sections beside the chosen one; on phones a list that slides into each section |
| `.sheet`, `.sheet-bar`, `.sheet-article`, `.prose` | The full-height detail view |
| `.palette` and its parts | The Ctrl/Cmd+K search |
| `.toast`, `.toast--error`, `.toast-action` | Confirmations under the topbar, with an optional action such as Undo in the accent: a raised charcoal pill, or a red one for an error |
| `.about-hero`, `.tech-stack`, `.release-list` | The About section |
| `.auth-card`, `.auth-mark`, `.flash`, `.wizard`, `.wiz-*`, `.error-code` | Sign-in, setup and error pages |
| `.signin`, `.signin-side`, `.signin-warp` | Sign-in and sign-up: the form beside the accent panel of listed meetings on a wide screen, and the way in, a WebGL tunnel of video tiles (`signin-warp.js`), kept but off (`WAY_IN` in `signin.js`) |
| `.ptr` | Pull to refresh on touch devices |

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
