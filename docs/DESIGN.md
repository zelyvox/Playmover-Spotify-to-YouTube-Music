# Nakil design system

Direction **Argus**, chosen by the operator on 2026-12-21 for 0.3.0 ("full
Argus"): Nakil looks and behaves like a Windows 11 app, modelled on the
Argus task manager (Ray-lea/Argus). Neutral Mica-like greys, hairline-bordered
cards, the system font, the Windows accent blue, dense information, and the
whole window used for work. The app opens dark by default (operator, 2026-12-21);
Settings → Appearance pins System / Light / Dark (`nakil.theme` in
localStorage, `src/lib/theme.svelte.ts`, applied before first paint by
`static/theme-init.js`). All values live as CSS custom properties in
`src/app.css`; components use the tokens, never raw colours.

The previous direction ("Kâğıt", warm paper with an ink-violet accent, a
centred column, Instrument Sans) is kept on `main` before 0.3.0 and under
the local tag `tasarim-kagit`.

## Principles

- **A Windows app, not a web page.** Fluent proportions: 4px controls, 8px
  cards, Segoe UI Variable, sentence case, quiet borders.
- **Dense and legible.** Tables, property lists and summary tiles before big
  empty cards and paragraphs. Copy stays short.
- **One loud thing.** The brand gradient is the logo mark only. Everything
  else is neutral grey and one accent for the primary action, selection,
  focus and progress. Series colours (`--c1..--c4`) only mark metrics and
  groups (a dot, a tinted group header).
- **Status colours are for status.** ok / warn / bad / info appear only on
  results and states.
- **Flat.** Cards are `--surface` with a 1px `--line`; only floating layers
  (menus, dialogs, toasts) carry a shadow. Never a card inside a card.
- **No eyebrows, no all-caps labels.**

## Palette

| Token | Light | Dark | Use |
|---|---|---|---|
| `--bg` | `#F3F3F3` | `#202020` | Window (Mica base) |
| `--bg-2` | `#EBEBEB` | `#1C1C1C` | Recessed wells, segmented controls |
| `--surface` | `#FBFBFB` | `#2B2B2B` | Cards, panes, inputs |
| `--surface-2` | `#F5F5F5` | `#323232` | Hover on surfaces |
| `--line` | `#E5E5E5` | `#383838` | Hairlines, card borders |
| `--line-2` | `#D6D6D6` | `#454545` | Control borders |
| `--text` | `#1A1A1A` | `#FFFFFF` | Primary text |
| `--text-2` | `#3D3D3D` | `#DEDEDE` | Secondary text |
| `--muted` | `#5D5D5D` | `#C5C5C5` | Labels, supporting text |
| `--faint` | `#6E6E6E` | `#A8A8A8` | Meta text, placeholders |
| `--accent` | `#005FB8` | `#60CDFF` | Primary button, selection, focus, progress |
| `--row-sel` | accent 7% | accent 9% | Current table row |
| `--c1..--c4` | blue, purple, amber, green | lifted for dark | Metric dots, group headers |
| `--ok` / `--warn` / `--bad` | `#0F7B0F` / `#9D5D00` / `#C42B1C` | `#6CCB5F` / `#FCE100` / `#FF99A4` | Status |

## Typography

`--font` Segoe UI Variable Text, `--font-display` Segoe UI Variable Display
(the system's own; nothing is bundled). Body 14, secondary 13 / 12 in
`--muted`; headings weight 600; big numbers in summary tiles weight 400 at
`--fs-2xl` (28) with `tabular-nums`. No negative letter-spacing.

## Layout

The shell (`src/routes/+page.svelte`), after Argus:

- **Title row** (52px): logo and name on the left; a centred search box
  (focus with Ctrl+F) that filters the list on the steps that have one and
  rests dimmed elsewhere; on the right the listening report and settings as
  bordered 36×32 tool buttons.
- **Tab row** (40px): the five steps and the listening report as tabs; the
  current one bold with a 16px accent underline that slides between tabs;
  finished steps carry a green check.
- **Content**: steps 2–4 and the report are *wide* (the whole window, 12px
  inset; each page lays itself out as a full-height grid and scrolls inside
  its own panes). Steps 0–1 are forms and stay in an 800px column with a
  left-aligned title and subtitle.
- **Status bar** (48px): chips on the left (version → What's new, Spotify
  and YouTube Music with a status dot and a short summary, "Sample data" in
  the browser build); on the right the hint or selection summary, Back and
  the primary action.

## Patterns

- **Summary tiles**: one bordered card split into equal tiles by vertical
  hairlines; each tile a series dot and label, the big number, a muted
  sub-line. A tile that opens something is a button and takes `--row-sel`
  while it is current.
- **Table card**: a header line (count, filters, bulk actions as a
  segmented control), a 34px column-header row, 40px rows; group headers
  are sticky with a coloured square dot, name, count badge and a tinted
  line. The current row gets `--row-sel` and a 3px accent bar on the left.
- **Detail pane** (340px, hidden under 900px): header with a 56px cover and
  title, two mini tiles, a property list (`dl`), then the items. With no
  current row it shows a Tips card and a short summary.
- **Settings card rows** (forms, Windows Settings style): icon tile, title
  and one-line description on the left, the control on the right; rows
  grouped in one card with hairlines; expanders open in place.
- **InfoBar**: small icon, bold title, text, a tinted status background,
  4px radius; for notes and warnings instead of large cards.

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
| Button | 32 high (`.sm` 28, `.lg` 40), padding 0 12, regular weight |
| Input / select | 32 high; focus = accent bottom edge (Fluent) |
| Checkbox | 16, radius 3 |
| Table row | 40 high; column header 34; group header 36 |
| Row cover | 24, `--r-xs`; detail cover 56, `--r` |
| Title row / tab row / status bar | 52 / 40 / 48 high |
| Detail pane | 340 wide (300 under 1180px, hidden under 900px) |
| `--r-xs` | 3 (checkbox, kbd, segments) |
| `--r-sm`, `--r` | 4 (buttons, inputs, menu items, rows) |
| `--r-lg`, `--r-xl` | 8 (cards, panes, menus, dialogs) |

## Elevation

- Cards: `--surface` + 1px `--line`, no shadow.
- `--shadow-xs`: selected segment, switch knob.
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
