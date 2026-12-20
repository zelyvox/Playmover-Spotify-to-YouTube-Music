// Shared motion settings. Svelte's JS transitions ignore the CSS
// `prefers-reduced-motion` rule, so every transition takes its duration from
// `dur()`, which returns 0 when the user asked for less motion.

import { cubicOut, quintOut } from "svelte/easing";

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

/** Default easing for things entering the screen. */
export const easeOut = quintOut;
export { cubicOut };
