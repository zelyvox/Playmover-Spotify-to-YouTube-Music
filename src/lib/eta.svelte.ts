// Remaining-time estimate for long jobs (matching, transfer). The rate comes
// from the recent progress only, so a slow start or a pause does not skew it.
import { t } from "$lib/i18n/index.svelte";

const WINDOW_MS = 60_000;
const MIN_DONE = 5;
const MIN_ELAPSED_MS = 3_000;

export class Eta {
  #samples: { t: number; n: number }[] = [];
  /** Remaining milliseconds, or null while there is not enough to go on. */
  remaining = $state<number | null>(null);

  /** Record that `done` of `total` items are finished now. */
  push(done: number, total: number) {
    const now = Date.now();
    const last = this.#samples.at(-1);
    if (last && done < last.n) this.#samples = []; // a new run started
    if (!last || done !== last.n) this.#samples.push({ t: now, n: done });
    while (this.#samples.length > 2 && now - this.#samples[0].t > WINDOW_MS) this.#samples.shift();
    const first = this.#samples[0];
    const span = now - first.t;
    const moved = done - first.n;
    if (done >= total) this.remaining = 0;
    else if (moved < MIN_DONE || span < MIN_ELAPSED_MS) this.remaining = null;
    else this.remaining = ((total - done) * span) / moved;
  }

  reset() {
    this.#samples = [];
    this.remaining = null;
  }
}

/** "About 4 min left", or the calculating line while the rate is unknown. */
export function etaText(ms: number | null): string {
  if (ms === null) return t("eta.calc");
  const min = Math.round(ms / 60_000);
  if (min < 1) return t("eta.lessMin");
  const h = Math.floor(min / 60);
  return h ? t("eta.hm", { h, m: min % 60 }) : t("eta.min", { m: min });
}
