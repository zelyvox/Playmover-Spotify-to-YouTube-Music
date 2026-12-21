<script lang="ts">
  // Journey hero for the source step: the Spotify library on the left, the
  // YouTube Music badge on the right, and notes and mini song cards riding an
  // arc between them on a calm loop. Pure CSS animation (transform and
  // opacity only), so the global reduced-motion rule leaves a still picture:
  // the riders then rest at fixed points along the arc.
  import { t } from "$lib/i18n/index.svelte";
  import Eq from "./Eq.svelte";

  // One crossing takes PERIOD seconds; riders leave every PERIOD / n seconds.
  // The stack lift and the badge pulse share that step (see the CSS).
  const PERIOD = 6.4;
  type Rider = { kind: "card" | "note"; glyph?: string; tone?: string; w: number; h: number };
  const RIDERS: Rider[] = [
    { kind: "card", tone: "var(--c1)", w: 58, h: 22 },
    { kind: "note", glyph: "♪", w: 16, h: 22 },
    { kind: "card", tone: "var(--c2)", w: 58, h: 22 },
    { kind: "note", glyph: "♫", w: 18, h: 22 },
  ];
  const STEP = PERIOD / RIDERS.length;
  // Resting points for reduced motion: fractions along the arc.
  const REST = [0.2, 0.4, 0.6, 0.8];
  const LIFT = 36;
  // Riders land ~92 % into a crossing; the badge pulses on that beat. As a
  // negative delay, so the first pulse does not wait a whole crossing.
  const ARRIVE = ((PERIOD * 0.92) % STEP) - STEP;
</script>

<section class="hero" aria-label={t("src.hero.label")} style:--period="{PERIOD}s" style:--step="{STEP}s" style:--arrive="{ARRIVE.toFixed(3)}s">
  <!-- Spotify: the library, fanned, with a record turning behind it -->
  <div class="dock sp" aria-hidden="true">
    <div class="art">
      <span class="disc"></span>
      <span class="sc s3"></span>
      <span class="sc s2"></span>
      <span class="sc s1">
        <span class="cov"></span>
        <span class="ln"><span></span><span></span></span>
      </span>
    </div>
    <span class="dl"><span class="dot"></span>Spotify</span>
  </div>

  <div class="lane">
    <div class="sky" aria-hidden="true">
      <svg class="trail" viewBox="0 0 100 84" preserveAspectRatio="none">
        <defs>
          <linearGradient id="jh-trail" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" class="g-sp" />
            <stop offset="1" class="g-yt" />
          </linearGradient>
        </defs>
        <path d="M 0 62 Q 50 -10 100 62" stroke="url(#jh-trail)" vector-effect="non-scaling-stroke" />
      </svg>
      {#each RIDERS as r, i (i)}
        {@const u = REST[i]}
        <span
          class="rider"
          style:--w="{r.w}px"
          style:--h="{r.h}px"
          style:--d="{-(i * STEP)}s"
          style:--rx="{u * 100}%"
          style:--ry="{(-4 * LIFT * u * (1 - u)).toFixed(1)}px"
          style:--lift="{-LIFT}px"
          style:--u={u}
        >
          <span class="arc">
            <span class={["glyph", r.kind]} style:--tone={r.tone}>
              {#if r.kind === "card"}
                <span class="mcov"></span>
                <span class="mln"><span></span><span></span></span>
              {:else}
                <span class="n n-sp">{r.glyph}</span>
                <span class="n n-yt">{r.glyph}</span>
              {/if}
            </span>
          </span>
        </span>
      {/each}
    </div>
    <p class="tag">{t("src.hero.tagline")}</p>
  </div>

  <!-- YouTube Music side: a red note disc (deliberately not YouTube's play
       logo: no brand marks, only colours and names) answers each arrival. -->
  <div class="dock yt" aria-hidden="true">
    <div class="art">
      <span class="badge">
        <span class="ring"></span>
        <span class="face">
          <svg width="20" height="20" viewBox="0 0 24 24"><path d="M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0Zm11-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </span>
      </span>
    </div>
    <span class="dl"><Eq active size={11} bars={3} color="var(--yt)" />YouTube Music</span>
  </div>
</section>

<style>
  .hero {
    /* Platform accents only. */
    --sp: #1db954;
    --yt: #ff0033;
    --base: 62px;
    position: relative;
    display: grid;
    grid-template-columns: 132px minmax(0, 1fr) 132px;
    align-items: stretch;
    gap: var(--s3);
    height: 132px;
    margin-bottom: var(--s5);
    padding: var(--s3) var(--s4);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background:
      radial-gradient(ellipse 30% 110% at 0% 50%, color-mix(in srgb, var(--sp) 10%, transparent), transparent),
      radial-gradient(ellipse 30% 110% at 100% 50%, color-mix(in srgb, var(--yt) 8%, transparent), transparent),
      var(--surface-glass);
    -webkit-backdrop-filter: var(--glass-blur);
    backdrop-filter: var(--glass-blur);
    overflow: hidden;
  }

  /* --- docks --- */
  .dock {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    min-width: 0;
  }
  .art {
    position: relative;
    width: 100%;
    height: 78px;
  }
  .dl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: var(--sp);
  }

  /* A record turning behind the stack: grooves, a green label, a sheen. */
  .disc {
    position: absolute;
    left: 50%;
    top: 4px;
    width: 58px;
    height: 58px;
    border-radius: 50%;
    background:
      radial-gradient(circle, #f4f4f4 0 1.6px, transparent 2px),
      radial-gradient(circle, var(--sp) 0 10px, color-mix(in srgb, var(--sp) 60%, #000) 10.5px 11.5px, transparent 12px),
      conic-gradient(transparent 0 6%, rgba(255, 255, 255, 0.26) 12%, transparent 20% 56%, rgba(255, 255, 255, 0.14) 62%, transparent 70%),
      repeating-radial-gradient(circle, #141414 0 1px, #2a2a2a 1px 2px),
      #141414;
    box-shadow: var(--shadow-xs);
    animation: jh-spin 7s linear infinite;
  }
  @keyframes jh-spin {
    to {
      transform: rotate(360deg);
    }
  }
  .sc {
    position: absolute;
    left: 6px;
    top: 30px;
    width: 72px;
    height: 26px;
    border: 1px solid var(--line-2);
    border-radius: var(--r);
    background: var(--surface-2);
    transform-origin: 0% 100%;
  }
  .sc.s3 {
    transform: translate(-2px, 8px) rotate(-12deg);
    opacity: 0.55;
  }
  .sc.s2 {
    transform: translate(-1px, 4px) rotate(-6deg);
    opacity: 0.8;
  }
  .sc.s1 {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 6px;
    background: var(--surface);
    box-shadow: var(--shadow-xs);
    animation: jh-lift var(--step) var(--ease-enter) infinite;
  }
  /* The top card lifts as each rider leaves (riders leave every --step). */
  @keyframes jh-lift {
    0% {
      transform: none;
    }
    14% {
      transform: translate(6px, -5px) rotate(3deg);
    }
    34%,
    100% {
      transform: none;
    }
  }
  .cov {
    width: 16px;
    height: 16px;
    flex: none;
    border-radius: var(--r-xs);
    background: color-mix(in srgb, var(--sp) 70%, var(--surface));
  }
  .ln {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 4px;
  }
  .ln span {
    height: 3px;
    border-radius: 2px;
    background: var(--line-2);
  }
  .ln span + span {
    width: 60%;
  }

  /* The YouTube Music side's note disc, with a ring on every arrival. */
  .badge {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 46px;
    height: 46px;
    margin: -23px 0 0 -23px;
  }
  .face {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--yt);
    color: #fff;
    box-shadow: 0 6px 18px -6px color-mix(in srgb, var(--yt) 70%, transparent);
    animation: jh-bump var(--step) var(--ease-enter) infinite;
    animation-delay: var(--arrive);
  }
  .ring {
    position: absolute;
    inset: -1px;
    border: 2px solid var(--yt);
    border-radius: 50%;
    opacity: 0;
    animation: jh-ring var(--step) var(--ease) infinite;
    animation-delay: var(--arrive);
  }
  @keyframes jh-bump {
    0% {
      transform: scale(1);
    }
    10% {
      transform: scale(1.07);
    }
    28%,
    100% {
      transform: scale(1);
    }
  }
  @keyframes jh-ring {
    0% {
      transform: scale(1);
      opacity: 0.6;
    }
    55%,
    100% {
      transform: scale(1.45);
      opacity: 0;
    }
  }

  /* --- lane --- */
  .lane {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .sky {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .trail {
    position: absolute;
    left: 0;
    top: 0;
    width: 100%;
    height: 84px;
    overflow: visible;
  }
  .trail path {
    fill: none;
    stroke-width: 1.5;
    stroke-dasharray: 2 7;
    stroke-linecap: round;
    opacity: 0.7;
  }
  .g-sp {
    stop-color: var(--sp);
  }
  .g-yt {
    stop-color: var(--yt);
  }

  /* A rider: the outer box spans the lane minus the rider's width, so
     translateX(100%) carries it end to end; the middle box draws the arc
     (two quadratic halves); the inner glyph fades in and out. */
  .rider {
    position: absolute;
    left: 0;
    top: calc(var(--base) - var(--h) / 2);
    width: calc(100% - var(--w));
    height: var(--h);
    transform: translateX(var(--rx));
    animation: jh-x var(--period) linear infinite;
    animation-delay: var(--d);
    pointer-events: none;
  }
  .arc {
    position: absolute;
    left: 0;
    top: 0;
    width: var(--w);
    height: var(--h);
    transform: translateY(var(--ry));
    animation: jh-y var(--period) infinite;
    animation-delay: var(--d);
  }
  .glyph {
    position: absolute;
    inset: 0;
    animation: jh-o var(--period) linear infinite;
    animation-delay: var(--d);
    will-change: transform, opacity;
  }
  @keyframes jh-x {
    from {
      transform: translateX(0);
    }
    to {
      transform: translateX(100%);
    }
  }
  @keyframes jh-y {
    0% {
      transform: translateY(0);
      animation-timing-function: cubic-bezier(0.5, 1, 0.89, 1);
    }
    50% {
      transform: translateY(var(--lift));
      animation-timing-function: cubic-bezier(0.11, 0, 0.5, 0);
    }
    100% {
      transform: translateY(0);
    }
  }
  @keyframes jh-o {
    0% {
      opacity: 0;
      transform: scale(0.7) rotate(-8deg);
    }
    10% {
      opacity: 1;
      transform: scale(1) rotate(-4deg);
    }
    50% {
      transform: scale(1.08) rotate(0deg);
    }
    88% {
      opacity: 1;
      transform: scale(1) rotate(4deg);
    }
    100% {
      opacity: 0;
      transform: scale(0.8) rotate(6deg);
    }
  }

  .glyph.card {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 5px 0 3px;
    border: 1px solid var(--line-2);
    border-radius: var(--r);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
  }
  .mcov {
    width: 14px;
    height: 14px;
    flex: none;
    border-radius: var(--r-xs);
    background: color-mix(in srgb, var(--tone) 55%, var(--surface));
  }
  .mln {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 3px;
  }
  .mln span {
    height: 2.5px;
    border-radius: 2px;
    background: var(--line-3);
  }
  .mln span + span {
    width: 55%;
    background: var(--line-2);
  }

  /* Notes leave green and arrive red: two glyphs cross-fade on the way. */
  .n {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 18px;
    line-height: 1;
    font-weight: 600;
  }
  .n-sp {
    color: var(--sp);
    opacity: calc(1 - var(--u));
    animation: jh-fade-out var(--period) linear infinite;
    animation-delay: var(--d);
  }
  .n-yt {
    color: var(--yt);
    opacity: var(--u);
    animation: jh-fade-in var(--period) linear infinite;
    animation-delay: var(--d);
  }
  @keyframes jh-fade-out {
    0%,
    25% {
      opacity: 1;
    }
    75%,
    100% {
      opacity: 0;
    }
  }
  @keyframes jh-fade-in {
    0%,
    25% {
      opacity: 0;
    }
    75%,
    100% {
      opacity: 1;
    }
  }

  .tag {
    flex: none;
    margin: 0;
    text-align: center;
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  @media (max-width: 640px) {
    .hero {
      grid-template-columns: 92px minmax(0, 1fr) 92px;
      gap: var(--s2);
      padding: var(--s3);
    }
    .sc {
      left: 0;
      width: 60px;
    }
    .disc {
      left: 40%;
    }
    .tag {
      white-space: normal;
      font-size: var(--fs-xs);
      line-height: 1.3;
    }
  }
</style>
