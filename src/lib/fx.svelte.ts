// Signature effects bus. Screens ask for a burst of music particles at a
// point; the ambient MusicField in the shell draws it. Nothing here draws.

export type BurstKind =
  /** A library finished loading. */
  | "load"
  /** One song confirmed or matched by hand. */
  | "ok"
  /** A playlist (or the whole transfer) finished. */
  | "done";

export interface Burst {
  id: number;
  kind: BurstKind;
  /** Viewport coordinates; omitted = centre of the window. */
  x?: number;
  y?: number;
  /** Particle count hint; the field caps it. */
  n?: number;
}

type Listener = (b: Burst) => void;

class Fx {
  #seq = 0;
  #listeners = new Set<Listener>();
  /** True while a long job runs: the field flows a little faster. */
  busy = $state(false);

  /** Fire a burst at a point (viewport px) or at an element's centre. */
  burst(kind: BurstKind, at?: { x: number; y: number } | Element | null, n?: number) {
    let x: number | undefined;
    let y: number | undefined;
    if (at instanceof Element) {
      const r = at.getBoundingClientRect();
      x = r.left + r.width / 2;
      y = r.top + r.height / 2;
    } else if (at) {
      ({ x, y } = at);
    }
    const b: Burst = { id: ++this.#seq, kind, x, y, n };
    for (const l of this.#listeners) l(b);
  }

  /** Subscribe; returns the unsubscribe function. */
  on(l: Listener): () => void {
    this.#listeners.add(l);
    return () => this.#listeners.delete(l);
  }
}

export const fx = new Fx();
