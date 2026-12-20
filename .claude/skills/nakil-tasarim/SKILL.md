---
name: nakil-tasarim
description: Nakil's interface design rules. Use before changing any screen, colour, spacing, type or motion in src/ (Svelte components, app.css), and when reviewing UI work.
---

# Nakil design

Goal: a calm, professional, minimal desktop tool. People come to move their
music and leave; the interface should feel quick and trustworthy, not loud.

**Source of truth:** `docs/DESIGN.md` (palette, type scale, spacing, sizes,
motion). Read it first. If a change needs a value that is not there, add it
to DESIGN.md in the same change instead of inventing a one-off.

## Principles

- **One loud thing.** The brand gradient lives in the logo only. Everywhere
  else: neutral surfaces and a single accent colour for the primary action,
  selection and progress. Status colours (ok/warn/bad) only for status.
- **Hierarchy from size, weight and space,** not from more boxes. Not
  everything is a card; group with spacing and a hairline where that is
  enough. Radius and shadow follow importance, not one value everywhere.
- **Skip the generated-UI tells:** all-caps eyebrow labels over every
  heading, meta strings glued with middle dots, one accented word in a
  headline, identical rounded cards with the same grey shadow.
- **Words are interface.** Plain verbs, sentence case, user's language
  ("YouTube Music hesabını bağla", not system terms). A button says what
  happens. Errors say what to do next, without apologising. TR and EN keys
  stay in step.
- **Motion answers input.** Short eased transitions (DESIGN.md tokens),
  transform/opacity only, nothing moves on its own except progress.
  `prefers-reduced-motion` turns it off (`$lib/motion.svelte`).
- **Values from the grid.** Spacing on 4px steps, control heights and radii
  from DESIGN.md. No stray 13px/17px values.

## Before handing over

Click through all steps in preview mode (`npm run dev`, sample data) and
check: contrast of muted text on surfaces (WCAG AA), keyboard focus visible,
nothing clipped in Turkish (longer words), `npm run check` at 0 errors.
