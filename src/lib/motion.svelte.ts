// Shared motion settings. Svelte's JS transitions ignore the CSS
// `prefers-reduced-motion` rule, so every transition takes its duration from
// `dur()`, which returns 0 when the user asked for less motion.
//
// Curves and timings follow Windows 11 (Fluent) motion, as Argus uses them:
// 83 ms fades, 167 ms standard, 250 ms for things that travel; dialogs grow
// from 96 % while fading in. Keep in step with the CSS tokens in app.css and
// docs/DESIGN.md.

import { cubicOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";

class Motion {
  reduced = $state(false);

  constructor() {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    this.reduced = mq.matches;
    mq.addEventListener?.("change", (e) => (this.reduced = e.matches));
  }
}

export const motion = new Motion();

/** A transition duration in ms, or 0 under reduced motion. */
export function dur(ms: number): number {
  return motion.reduced ? 0 : ms;
}

/** Stagger delay for list items, capped so long lists do not crawl in. */
export function stagger(i: number, step = 28, max = 8): number {
  return motion.reduced ? 0 : Math.min(i, max) * step;
}

/** Standard durations (ms). */
export const T = { fade: 83, exit: 100, med: 167, slow: 250 } as const;

/** CSS-style cubic-bezier(x1, y1, x2, y2) as an easing function. */
export function bezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  const at = (a: number, b: number, s: number) => 3 * a * s * (1 - s) ** 2 + 3 * b * s * s * (1 - s) + s ** 3;
  return (t: number) => {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    let lo = 0;
    let hi = 1;
    let s = t;
    for (let i = 0; i < 24; i++) {
      s = (lo + hi) / 2;
      if (at(x1, x2, s) < t) lo = s;
      else hi = s;
    }
    return at(y1, y2, s);
  };
}

/** Fluent decelerate: things entering the screen. */
export const easeOut = bezier(0.1, 0.9, 0.2, 1);
/** Ease-out-cubic-like: page and panel slides. */
export const easeEnter = bezier(0.33, 1, 0.68, 1);
/** Fluent "move between two places": indicators, reorder. */
export const easeMove = bezier(0.33, 0, 0.1, 1);
/** Fast-out, slow-in settle: dialog growth. */
export const easeSettle = bezier(0, 0, 0, 1);
export { cubicOut };

/**
 * Dialog / popover presence: grows from 96 % to full size over 250 ms
 * while fading in over the first 83 ms; leaves by receding to 96 % over
 * 167 ms while fading out over 100 ms.
 */
export function popIn(_node: Element, { small = 0.96 } = {}): TransitionConfig {
  const d = dur(T.slow);
  const fadeShare = T.fade / T.slow;
  return {
    duration: d,
    css: (t) => {
      const s = 1 - (1 - small) * (1 - easeSettle(t));
      const o = Math.min(1, t / fadeShare);
      return `transform: scale(${s}); opacity: ${o}`;
    },
  };
}
export function popOut(_node: Element, { small = 0.96 } = {}): TransitionConfig {
  const d = dur(T.med);
  const fadeShare = T.exit / T.med;
  return {
    duration: d,
    // Svelte runs outros with t going 1 → 0; u is time since leaving began.
    css: (t) => {
      const u = 1 - t;
      const s = 1 - (1 - small) * easeSettle(u);
      const o = Math.max(0, 1 - u / fadeShare);
      return `transform: scale(${s}); opacity: ${o}`;
    },
  };
}
