# Nakil design system

Direction **Kâğıt** ("paper"), chosen by the operator on 2026-12-20: a warm,
light, paper-like canvas, ink-dark text and one ink-violet accent. Its dark
counterpart **Erik** ("plum", added the same day at the operator's request):
a warm plum-tinted dark with a lavender accent, the same violet lifted for a
dark ground. The app follows the system theme by default; Settings →
Appearance pins System / Light / Dark (`nakil.theme` in localStorage,
`src/lib/theme.svelte.ts`, applied before first paint by
`static/theme-init.js`). Calm and
professional: a desktop tool people use once to move their music and then
close. All values live as CSS custom properties in `src/app.css`; components
use the tokens, never raw colours.

## Principles

- **One loud thing.** The brand gradient (green→blue→violet→pink) is the
  logo mark only (`--brand-grad`). Everything else is neutral paper, ink, and
  one accent for the primary action, selection, focus and progress.
- **Status colours are for status.** ok / warn / bad / info appear only on
  results and states, never as decoration.
- **Hairlines before boxes.** Group with spacing and a 1px line. A card is
  for a real, separate object (a source option, a playlist row). Never a
  card inside a card.
- **Flat.** No glows, no coloured shadows, no gradient text. Only floating
  layers (menus, dialogs, toasts) carry a shadow.
- **No eyebrows, no all-caps labels.** Sentence case everywhere.

## Palette

| Token | Value | Use |
|---|---|---|
| `--bg` | `#F4F2ED` | Main canvas |
| `--bg-2` | `#ECE9E2` | Recessed wells, segmented controls, table header |
| `--surface` | `#FBFAF7` | Raised: cards, inputs, menus |
| `--surface-2` | `#F0EDE6` | Hover on surfaces, secondary button hover |
| `--surface-3` | `#E6E2D9` | Pressed, progress track |
| `--line` | `#E0DBD0` | Hairlines, card borders |
| `--line-2` | `#D0C9BB` | Control borders |
| `--text` | `#1C1B18` | Primary text (15.4:1 on bg) |
| `--text-2` | `#45423B` | Secondary text (9.0:1) |
| `--muted` | `#5F5B53` | Supporting text, labels (6.0:1) |
| `--faint` | `#6B665D` | Meta text, placeholders, icons (4.6:1 on bg-2) |
| `--accent` | `#4B3BC4` | Primary button, selection, focus, progress |
| `--accent-hover` | `#3F30AE` | Primary button hover |
| `--accent-soft` | accent at 9% | Selected row / option tint |
| `--accent-line` | accent at 35% | Selected option border |
| `--on-accent` | `#FFFFFF` | Text on accent (7.7:1) |
| `--ok` | `#1B7046` | Matched, done |
| `--warn` | `#8F5B00` | Uncertain, needs review |
| `--bad` | `#B4323F` | Not found, failed, destructive |
| `--info` | `#24639A` | Cached, informational |

### Dark (Erik)

Same token names under `:root[data-theme="dark"]`; contrast measured on
`--bg`.

| Token | Value | Contrast |
|---|---|---|
| `--bg` / `--bg-2` | `#18141B` / `#131016` | |
| `--surface` / `-2` / `-3` | `#201B24` / `#28222D` / `#332C39` | |
| `--line` / `-2` / `-3` | `#2E2833` / `#3D3542` / `#4D4453` | |
| `--text` | `#EFE9E2` | 15.1:1 |
| `--text-2` | `#CFC6BD` | 10.8:1 |
| `--muted` | `#A89E95` | 6.9:1 |
| `--faint` | `#9A9087` | 5.7:1 (≥4.5:1 on surface-2) |
| `--accent` / `--on-accent` | `#B9A8FF` / `#1A1330` | 8.8:1 / 8.6:1 |
| `--ok` / `--warn` / `--bad` / `--info` | `#6CCB98` / `#E6B566` / `#F2848A` / `#86BBEC` | ≥7.3:1 |

Helper tokens kept per theme: `--line-3` (hover border), `--check`
(checkbox and radio border), `--focus-ring`, `--selection`, `--scrollbar`,
`--spinner-track`, `--bad-line`, `--bar-dim`, `--knob`, `--chev` (select
arrow), `--hover`, `--press-bg`, `--scrim`, shadows. Components never use
raw colours; the logo gradient is the only exception.

Each status colour has a `-soft` tint (10%) for pill backgrounds; text on
the tint uses the solid colour.

## Typography

**Instrument Sans** (chosen by the operator on 2026-12-20, replacing the
system Segoe UI), bundled in `static/fonts/` as one variable woff2 per
subset (latin, latin-ext for Turkish ğ ş İ; ı is in latin), weights
400–700, SIL OFL 1.1 (`static/fonts/OFL-InstrumentSans.txt`). The CSP
forbids remote fonts, so it must stay bundled. Segoe UI is the fallback;
Cascadia Mono for code and file names.

| Token | Size / line height | Weight | Use |
|---|---|---|---|
| `--fs-xs` | 12 / 16 | 500 | Pills, meta, table header |
| `--fs-sm` | 13 / 18 | 400 | Secondary text, small buttons, labels |
| `--fs-md` | 14 / 20 | 400 | Body, buttons, inputs |
| `--fs-lg` | 16 / 22 | 600 | Section titles, dialog titles |
| `--fs-xl` | 26 / 30 | 600 | Page title (one per screen, centred, -0.02em) |
| `--fs-2xl` | 32 / 36 | 600 | Match percentage, library totals (select step) |
| `--fs-3xl` | 48 / 48 | 600 | Listening report hours (one per app) |

Headings: tracking -0.01em. Numbers in tables and counters use
`font-variant-numeric: tabular-nums`.

## Layout

**Focused column** (chosen by the operator on 2026-12-20, replacing the left
sidebar): one task on screen at a time.

- **Top bar** (56px): logo and name on the left; the five steps as pills in
  the centre, the current one filled with a sliding surface pill and an
  accent number, finished ones with a check; on the right the listening
  report, the version label (opens What's new) and the settings menu.
  Account status (Spotify, YouTube Music) lives in the settings menu.
  Under 1000px the report shows only its icon; under 860px steps other
  than the current one show only their number.
- **Content**: a centred column, `--col` (800px) wide, 32px from the top.
  Page title and subtitle are centred; everything below shares the
  column's left and right edges.
- **Bottom bar** (64px): Back on the left, hint and the primary action on
  the right, aligned to the same column.

## Select step

"What should we move?" (`StepSelect.svelte`, redesigned 2026-12-21 after the
operator found the flat row stack too plain):

- **Your library** first: liked songs and saved albums as two cards side by
  side (one spans the row when the other is missing). Name, the total in
  `--fs-2xl`, a checkbox; below a hairline, how liked songs move (two
  option rows, privacy when they become a playlist) or where albums go.
  A selected card takes the `--accent-line` border. "Show songs" opens one
  shared preview under the cards.
- **Playlists**: title with the count; on the right one privacy switch for
  every list (a segment is lit only while all lists share it). The panel
  head (select all, search, "n / m selected") sticks to the top while
  scrolling. Rows: checkbox, 40px cover (image when the core sends one,
  otherwise initials), name, a sub line of song count, owner and sync
  state ("Previously transferred" in `--info` with a refresh icon, new
  songs in `--ok`), then a quiet per-list privacy select (borderless until
  hover, hidden while the row is off) and the preview chevron.
- The selection summary ("7 lists selected, 60 unique songs") sits in the
  bottom bar beside the primary action.
- Preview: `npm run dev` then `/?demo=big` loads a 1,174-song, 44-list
  sample library with long Turkish names.

## Updates

Modelled on the Argus task manager's update flow (studied 2026-12-20, layout
and values adapted). One surface for the whole update:

- **Offer**: a quiet banner at the top of the column ("Nakil X hazır",
  Later / View). Never installs on its own.
- **Update dialog** (`UpdateScreen.svelte`, 520px): logo and a title that
  follows the phase (ready → downloading → installing → restarting); the
  release date; Current → New version tiles (the new one accent-tinted);
  a facts row (size or received / total MB, "Signature verified" once the
  download passed the minisign check, source); a 3px progress bar
  (determinate while downloading, a 40% sweep otherwise); the release notes;
  a hint that lists, matches and settings are kept. Footer: GitHub (ghost)
  left; Later and "Install and restart" right. While installing the dialog
  cannot be closed and the primary shows a spinner with the phase.
- **Failure**: the same dialog turns to an alert mark and a plain reason;
  Close or Retry. Nothing changed and the app keeps running.
- Parts rise in on open: 16px, 560 ms on `cubic-bezier(0.2, 0.8, 0.2, 1)`,
  60 ms apart. After the restart, What's new opens for the new version.
- Preview: `npm run dev` then `/?demo=update` or `/?demo=update-error`
  plays a fake update (development builds only).

## Spacing

4px grid: `--s1` 4, `--s2` 8, `--s3` 12, `--s4` 16, `--s5` 20, `--s6` 24,
`--s8` 32, `--s10` 40, `--s12` 48. Page padding 32 horizontal; space above a
section title is larger than below it (24 / 12).

## Sizes and radii

| Element | Size |
|---|---|
| Button | 32 high (`.sm` 28, `.lg` 40), padding 0 14 |
| Input / select | 36 high |
| Checkbox | 16, radius 4 |
| List cover | 40, `--r`; placeholder: two initials on `--bg-2` |
| Library card art | 48, `--r-lg`, accent-soft |
| Top bar | 56 high |
| Content column | `--col` 800 max, 24 side padding |
| Bottom bar | 64 high, actions aligned to the column |
| `--r-xs` | 4 (checkbox, kbd, code) |
| `--r-sm` | 6 (small buttons, menu items) |
| `--r` | 8 (buttons, inputs, list rows) |
| `--r-lg` | 12 (cards, panels) |
| `--r-xl` | 14 (dialogs) |

## Elevation

- Cards: `--surface` + 1px `--line`, no shadow.
- `--shadow-xs`: selected segment, switch knob, sidebar indicator.
- `--shadow-pop`: menus and toasts.
- `--shadow-dialog`: dialogs, over a `--scrim` backdrop.

## Motion

Input is answered within a frame; nothing moves on its own except progress.
Only `transform` and `opacity` animate. `prefers-reduced-motion` turns motion
off: CSS through the global rule in `app.css`, Svelte transitions through
`dur()` in `src/lib/motion.svelte.ts`.

Values follow Windows 11 (Fluent) motion as the Argus task manager uses it
(studied 2026-12-20; values adapted, no code copied). JS transitions use the
same curves from `src/lib/motion.svelte.ts` (`easeOut`, `easeEnter`,
`easeMove`, `easeSettle`, `T`, `popIn`/`popOut`).

| Token | Value | Use |
|---|---|---|
| `--ease` | `cubic-bezier(0.1, 0.9, 0.2, 1)` | Fluent decelerate: things entering |
| `--ease-enter` | `cubic-bezier(0.33, 1, 0.68, 1)` | Page slides, icon nudges |
| `--ease-move` | `cubic-bezier(0.33, 0, 0.1, 1)` | Moving between two places (sidebar indicator) |
| `--ease-in` | `cubic-bezier(0.7, 0, 1, 0.5)` | Exits |
| `--ease-soft` | `cubic-bezier(0.25, 0.8, 0.25, 1)` | Colour and border changes |
| `--t-fade` | 83ms | Opacity fade-in of a popping surface |
| `--t-fast` | 120ms | Hover, colour |
| `--t` | 167ms | Standard transitions, scrim fade |
| `--t-slow` | 250ms | Page slide, indicator move, dialog growth |
| `--press` | 0.97 | Scale on press (60ms ease-out) |

Patterns:

- **Dialogs and menus** (`popIn` / `popOut`): grow from 96 % to full size
  over 250 ms on `cubic-bezier(0, 0, 0, 1)` while fading in over the first
  83 ms; leave by receding to 96 % over 167 ms, fading out in 100 ms. The
  scrim fades over 167 ms.
- **Pages** slide 24px from the side the user moves towards, fully opaque,
  250 ms on `--ease-enter`; the header fades up 4px in 167 ms.
- **Step indicator** (the pill in the top bar) glides between steps, 250 ms on `--ease-move`.
- **Icon micro-motion**: on hover an icon moves once and returns: arrows and
  chevrons nudge 2px where they point, external-link 1.5px up-right,
  download down (420 ms); refresh turns once (620 ms); the gear swings
  -60° (460 ms). Every motion is ≤ 700 ms and ends at rest.

No bounce or elastic easing.
