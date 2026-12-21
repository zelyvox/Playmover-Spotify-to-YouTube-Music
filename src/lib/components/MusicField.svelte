<script lang="ts">
  // The Playmover signature: a calm field of music drifting left to right
  // behind the whole app, coloured along the journey from Spotify green
  // through blue and violet to YouTube red. Screens fire short bursts through
  // the fx bus ($lib/fx.svelte). Under reduced motion the field is drawn once
  // and holds still; bursts are skipped.
  import { onMount } from "svelte";
  import { fx, type Burst } from "$lib/fx.svelte";
  import { motion } from "$lib/motion.svelte";
  import { theme } from "$lib/theme.svelte";

  let canvas: HTMLCanvasElement | undefined = $state();

  // --- colour journey (brand colours; the field is the one place outside
  // the logo where they appear) -------------------------------------------
  const STOPS: [number, number, number, number][] = [
    [0, 0x1d, 0xb9, 0x54], // Spotify green
    [0.38, 0x4f, 0xb8, 0xe8], // blue
    [0.68, 0x9f, 0x8c, 0xff], // violet
    [1, 0xff, 0x00, 0x33], // YouTube red
  ];
  const LUT_N = 64;
  const LUT: string[] = [];
  for (let i = 0; i < LUT_N; i++) {
    const p = i / (LUT_N - 1);
    let k = 0;
    while (k < STOPS.length - 2 && p > STOPS[k + 1][0]) k++;
    const [p0, r0, g0, b0] = STOPS[k];
    const [p1, r1, g1, b1] = STOPS[k + 1];
    const u = (p - p0) / (p1 - p0);
    LUT.push(`rgb(${Math.round(r0 + (r1 - r0) * u)},${Math.round(g0 + (g1 - g0) * u)},${Math.round(b0 + (b1 - b0) * u)})`);
  }
  const lut = (p: number) => LUT[Math.max(0, Math.min(LUT_N - 1, (p * (LUT_N - 1)) | 0))];

  // --- glyphs (unit paths, about 12px tall at scale 1) ---------------------
  const NOTE = typeof Path2D === "undefined" ? null : new Path2D();
  const NOTES = typeof Path2D === "undefined" ? null : new Path2D();
  if (NOTE && NOTES) {
    // ♪ head, stem, flag
    NOTE.ellipse(0, 0, 3.1, 2.3, -0.35, 0, Math.PI * 2);
    NOTE.rect(2.2, -10.5, 1.2, 10);
    NOTE.moveTo(3.4, -10.5);
    NOTE.bezierCurveTo(5.6, -9.2, 7.2, -7.6, 6.2, -4.6);
    NOTE.bezierCurveTo(6.4, -6.6, 5.2, -7.6, 3.4, -8.2);
    NOTE.closePath();
    // ♫ two heads, two stems, a beam
    NOTES.ellipse(-3.2, 0.6, 2.9, 2.1, -0.35, 0, Math.PI * 2);
    NOTES.ellipse(4.2, -1.2, 2.9, 2.1, -0.35, 0, Math.PI * 2);
    NOTES.rect(-1.2, -9.6, 1.1, 9.8);
    NOTES.rect(6.2, -11.4, 1.1, 9.8);
    NOTES.moveTo(-1.2, -9.6);
    NOTES.lineTo(7.3, -11.4);
    NOTES.lineTo(7.3, -8.8);
    NOTES.lineTo(-1.2, -7.0);
    NOTES.closePath();
  }

  // --- ambient particles (struct of arrays, no allocation per frame) -------
  const AMB = 120;
  // kind: 0 dot, 1 note, 2 two notes, 3 vinyl
  const aKind = new Uint8Array(AMB);
  const aX = new Float32Array(AMB);
  const aY = new Float32Array(AMB);
  const aVx = new Float32Array(AMB);
  const aSize = new Float32Array(AMB);
  const aAlpha = new Float32Array(AMB);
  const aAmp = new Float32Array(AMB);
  const aFreq = new Float32Array(AMB);
  const aPhase = new Float32Array(AMB);
  const aRot = new Float32Array(AMB);
  const aSpin = new Float32Array(AMB);
  /** 0..1: particles above the current density stay hidden (fade). */
  const aTier = new Float32Array(AMB);
  const aVis = new Float32Array(AMB);

  // --- burst particles ----------------------------------------------------
  const BUR = 160;
  const bKind = new Uint8Array(BUR);
  const bX = new Float32Array(BUR);
  const bY = new Float32Array(BUR);
  const bVx = new Float32Array(BUR);
  const bVy = new Float32Array(BUR);
  const bSize = new Float32Array(BUR);
  const bLife = new Float32Array(BUR); // seconds left; <= 0 is free
  const bMax = new Float32Array(BUR);
  const bRot = new Float32Array(BUR);
  const bSpin = new Float32Array(BUR);
  const bCol = new Uint8Array(BUR); // LUT index, 255 = the ok colour
  let bNext = 0;

  let W = 0;
  let H = 0;
  let dpr = 1;
  let ctx: CanvasRenderingContext2D | null = null;
  let raf = 0;
  let last = 0;
  let time = 0;
  /** Smoothed 0 (rest) .. 1 (busy). */
  let energy = 0;
  let okColour = "#6ccb5f";

  // Visible on purpose (operator: the first, near-invisible field read as
  // "nothing of its own"). Text sits on glass panes, which mute the field.
  const alphaMul = () => (theme.dark ? 1 : 0.8);

  function seed(i: number, anywhere: boolean) {
    const r = Math.random();
    const k = r < 0.4 ? 0 : r < 0.68 ? 1 : r < 0.88 ? 2 : 3;
    aKind[i] = k;
    aX[i] = anywhere ? Math.random() * W : -20 - Math.random() * 60;
    aY[i] = Math.random() * H;
    // px per second at rest
    aVx[i] = k === 0 ? 9 + Math.random() * 14 : 7 + Math.random() * 10;
    aSize[i] = k === 0 ? 1.2 + Math.random() * 2 : k === 3 ? 7 + Math.random() * 7 : 1.1 + Math.random() * 0.8;
    aAlpha[i] = k === 0 ? 0.25 + Math.random() * 0.2 : k === 3 ? 0.22 + Math.random() * 0.16 : 0.28 + Math.random() * 0.22;
    aAmp[i] = 6 + Math.random() * 14;
    aFreq[i] = 0.1 + Math.random() * 0.25;
    aPhase[i] = Math.random() * Math.PI * 2;
    aRot[i] = (Math.random() - 0.5) * 0.5;
    aSpin[i] = k === 3 ? 0.6 + Math.random() * 0.8 : (Math.random() - 0.5) * 0.3;
    if (anywhere) {
      aTier[i] = Math.random();
      // Fade in on first paint; a still field shows at once.
      aVis[i] = motion.reduced && aTier[i] < 0.72 ? 1 : 0;
    }
  }

  function resize() {
    if (!canvas) return;
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    const nw = window.innerWidth;
    const nh = window.innerHeight;
    const first = W === 0;
    // Keep particles in place on resize; spread them on the first layout.
    if (!first) {
      const sx = nw / W;
      const sy = nh / H;
      for (let i = 0; i < AMB; i++) {
        aX[i] *= sx;
        aY[i] *= sy;
      }
    }
    W = nw;
    H = nh;
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
    if (first) for (let i = 0; i < AMB; i++) seed(i, true);
    if (motion.reduced) draw();
  }

  function drawGlyph(c: CanvasRenderingContext2D, kind: number, x: number, y: number, s: number, rot: number) {
    if (kind === 0) {
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.beginPath();
      c.arc(x, y, s, 0, Math.PI * 2);
      c.fill();
      return;
    }
    const cs = Math.cos(rot) * dpr;
    const sn = Math.sin(rot) * dpr;
    if (kind === 3) {
      // vinyl: disc, a groove ring, the label hole, a sheen
      c.setTransform(cs, sn, -sn, cs, x * dpr, y * dpr);
      c.beginPath();
      c.arc(0, 0, s, 0, Math.PI * 2);
      c.arc(0, 0, s * 0.22, 0, Math.PI * 2, true);
      c.fill();
      const a = c.globalAlpha;
      c.globalAlpha = a * 0.9;
      c.lineWidth = 0.7;
      c.beginPath();
      c.arc(0, 0, s * 0.66, 0, Math.PI * 2);
      c.stroke();
      c.globalAlpha = a * 1.4;
      c.lineWidth = 1;
      c.beginPath();
      c.arc(0, 0, s * 0.84, -0.5, 0.35);
      c.stroke();
      c.globalAlpha = a;
      return;
    }
    c.setTransform(cs * s, sn * s, -sn * s, cs * s, x * dpr, y * dpr);
    const p = kind === 1 ? NOTE : NOTES;
    if (p) c.fill(p);
  }

  function draw() {
    const c = ctx;
    if (!c) return;
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.clearRect(0, 0, canvas!.width, canvas!.height);
    const am = alphaMul();
    for (let i = 0; i < AMB; i++) {
      const v = aVis[i];
      if (v <= 0.01) continue;
      const x = aX[i];
      const y = aY[i] + Math.sin(time * aFreq[i] * Math.PI * 2 + aPhase[i]) * aAmp[i];
      if (x < -24 || x > W + 24) continue;
      const col = lut(x / W);
      c.fillStyle = col;
      c.strokeStyle = col;
      c.globalAlpha = aAlpha[i] * am * v * (0.9 + 0.25 * energy);
      drawGlyph(c, aKind[i], x, y, aSize[i], aRot[i] + Math.sin(time * 0.4 + aPhase[i]) * 0.15);
    }
    for (let i = 0; i < BUR; i++) {
      const l = bLife[i];
      if (l <= 0) continue;
      const t = 1 - l / bMax[i];
      const col = bCol[i] === 255 ? okColour : LUT[bCol[i]];
      c.fillStyle = col;
      c.strokeStyle = col;
      // pop in over the first 10 %, then fade
      const fadeIn = Math.min(1, t / 0.1);
      c.globalAlpha = (theme.dark ? 0.6 : 0.5) * fadeIn * (1 - t) ** 1.6;
      drawGlyph(c, bKind[i], bX[i], bY[i], bSize[i] * (0.85 + 0.3 * fadeIn), bRot[i]);
    }
    c.globalAlpha = 1;
  }

  function step(dt: number) {
    time += dt;
    const target = fx.busy ? 1 : 0;
    energy += (target - energy) * Math.min(1, dt * 1.5);
    const speed = 1 + 0.85 * energy;
    const density = 0.72 + 0.28 * energy;
    for (let i = 0; i < AMB; i++) {
      aX[i] += aVx[i] * speed * dt;
      aRot[i] += aSpin[i] * dt * (aKind[i] === 3 ? 1 : 0.2);
      const want = aTier[i] < density ? 1 : 0;
      aVis[i] += (want - aVis[i]) * Math.min(1, dt * 1.2);
      if (aX[i] > W + 24) seed(i, false);
    }
    const drag = Math.exp(-2.6 * dt);
    for (let i = 0; i < BUR; i++) {
      if (bLife[i] <= 0) continue;
      bLife[i] -= dt;
      bVx[i] *= drag;
      bVy[i] = bVy[i] * drag - 26 * dt; // notes float up as they go
      bX[i] += bVx[i] * dt;
      bY[i] += bVy[i] * dt;
      bRot[i] += bSpin[i] * dt;
    }
  }

  function frame(now: number) {
    raf = 0;
    const dt = last ? Math.min(0.05, (now - last) / 1000) : 1 / 60;
    last = now;
    step(dt);
    draw();
    schedule();
  }
  function schedule() {
    if (raf || motion.reduced || document.hidden || !ctx) return;
    raf = requestAnimationFrame(frame);
  }
  function stop() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
    last = 0;
  }

  const BURST = {
    load: { n: 28, v0: 70, v1: 230, s0: 1.0, s1: 1.5, life: 1.15, ok: false },
    ok: { n: 8, v0: 40, v1: 110, s0: 0.75, s1: 1.0, life: 0.9, ok: true },
    done: { n: 46, v0: 90, v1: 300, s0: 1.0, s1: 1.7, life: 1.2, ok: false },
  } as const;

  function onBurst(b: Burst) {
    if (motion.reduced || document.hidden || !ctx) return;
    const cfg = BURST[b.kind];
    const n = Math.min(b.kind === "ok" ? 10 : 60, b.n ?? cfg.n);
    const x = b.x ?? W / 2;
    const y = b.y ?? H / 2;
    for (let j = 0; j < n; j++) {
      const i = bNext;
      bNext = (bNext + 1) % BUR;
      const r = Math.random();
      const k = r < 0.45 ? 0 : r < 0.75 ? 1 : r < 0.93 ? 2 : 3;
      const a = (j / n) * Math.PI * 2 + Math.random() * 0.6;
      const v = cfg.v0 + Math.random() * (cfg.v1 - cfg.v0);
      bKind[i] = k;
      bX[i] = x;
      bY[i] = y;
      bVx[i] = Math.cos(a) * v;
      bVy[i] = Math.sin(a) * v - 20;
      const sc = cfg.s0 + Math.random() * (cfg.s1 - cfg.s0);
      bSize[i] = k === 0 ? 1.6 * sc + 0.6 : k === 3 ? 5 * sc : 0.8 * sc;
      bMax[i] = cfg.life * (0.8 + Math.random() * 0.2);
      bLife[i] = bMax[i];
      bRot[i] = (Math.random() - 0.5) * 0.8;
      bSpin[i] = (Math.random() - 0.5) * 3;
      bCol[i] = cfg.ok ? 255 : (Math.random() * LUT_N) | 0;
    }
    schedule();
  }

  function readOk() {
    const v = getComputedStyle(document.documentElement).getPropertyValue("--ok").trim();
    if (v) okColour = v;
  }

  onMount(() => {
    ctx = canvas?.getContext("2d") ?? null;
    if (!ctx) return;
    resize();
    readOk();
    draw();
    schedule();
    const off = fx.on(onBurst);
    const onVis = () => {
      if (document.hidden) stop();
      else schedule();
    };
    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("resize", resize);
    return () => {
      off();
      stop();
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("resize", resize);
    };
  });

  // Theme or motion preference changed: re-read the ok colour, redraw the
  // still field, or start / stop the loop.
  $effect(() => {
    void theme.dark;
    const reduced = motion.reduced;
    if (!ctx) return;
    // The theme attribute is set in the same tick; read after it lands.
    queueMicrotask(() => {
      readOk();
      if (reduced) {
        stop();
        for (let i = 0; i < AMB; i++) aVis[i] = aTier[i] < 0.72 ? 1 : 0;
        bLife.fill(0);
        draw();
      } else schedule();
    });
  });
</script>

<canvas class="field" bind:this={canvas} aria-hidden="true"></canvas>

<style>
  .field {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 0;
    pointer-events: none;
    /* The journey in light: Spotify green rising at the left, YouTube red
       at the right, behind the particles. */
    background:
      radial-gradient(60% 70% at 0% 100%, rgba(29, 185, 84, 0.16), transparent 70%),
      radial-gradient(55% 65% at 100% 0%, rgba(255, 0, 51, 0.12), transparent 70%),
      radial-gradient(40% 50% at 55% 55%, rgba(159, 140, 255, 0.06), transparent 70%);
  }
</style>
