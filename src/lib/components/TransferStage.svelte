<script lang="ts">
  // Transfer stage: the centrepiece while a transfer runs. A Spotify dock on
  // the left (songs still waiting), a YouTube Music dock on the right (songs
  // moved, counting up), and song cards flying between them along an arc.
  // Cards follow the progress events: each newly processed song becomes a
  // card; big jumps are sampled down to a few cards with a "+N" chip, so the
  // stage never queues hundreds of animations. Only transform and opacity
  // move (Web Animations). Reduced motion: no cards, counters only.
  import { untrack } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { app, sentKeys } from "$lib/state.svelte";
  import { fx } from "$lib/fx.svelte";
  import { motion, dur, T, easeOut } from "$lib/motion.svelte";
  import { t, num } from "$lib/i18n/index.svelte";
  import type { PlanItem, Track } from "$lib/types";
  import Icon from "./Icon.svelte";
  import Num from "./Num.svelte";

  let {
    items,
    done,
    all,
    final,
    curName,
    curKind,
    curStatus,
    pct,
    pctFirst,
    etaLine,
  }: {
    items: PlanItem[];
    /** Songs (or albums) processed so far, over all items. */
    done: number;
    all: number;
    /** Songs added, once the transfer finished well; null while running. */
    final: number | null;
    curName: string | null;
    curKind: PlanItem["kind"] | null;
    curStatus: string;
    pct: number;
    pctFirst: boolean;
    etaLine: string;
  } = $props();

  const ICON = { liked: "heart", playlist: "list", albums: "disc" } as const;
  const MAX_ON_STAGE = 6;
  const MAX_QUEUE = 6;
  const PER_TICK = 3;
  const FLIGHT_MS = 1150;
  const TONES = ["var(--c1)", "var(--c2)", "var(--c3)", "var(--c4)"];

  interface Song {
    title: string;
    artist: string;
    /** No per-song data: the card shows the item name and a note icon. */
    plain: boolean;
  }
  interface Card extends Song {
    id: number;
    initials: string;
    tone: string;
    /** Songs this card stands for beyond itself (compressed jumps). */
    extra: number;
    arc: number;
    dy: number;
  }

  let cards = $state<Card[]>([]);
  let ytEl = $state<HTMLElement>();
  let ringEl = $state<HTMLElement>();
  let faceEl = $state<HTMLElement>();
  let stackTopEl = $state<HTMLElement>();

  const settled = $derived(final !== null);
  const waiting = $derived(Math.max(0, all - done));

  // Source tracks by match key, to name the songs in each item.
  const byKey = $derived.by(() => {
    const m = new Map<string, Track>();
    for (const r of Object.values(app.matchCache)) m.set(r.key, r.source);
    return m;
  });

  function songAt(it: PlanItem, i: number, total: number): Song {
    if (it.kind === "albums") {
      const a = it.albums?.[i];
      if (a) return { title: a.title, artist: a.artists.join(", "), plain: false };
    } else {
      // "Only new" runs move the tail of the list (new songs are appended).
      const keys = sentKeys(it);
      const off = Math.max(0, keys.length - total);
      const k = keys[off + i];
      const tr = k ? byKey.get(k) : undefined;
      if (tr) return { title: tr.title, artist: tr.artists.join(", "), plain: false };
    }
    return { title: it.name, artist: "", plain: true };
  }

  function initials(s: string): string {
    const w = s
      .replace(/[([{].*?[)\]}]/g, " ")
      .split(/\s+/)
      .filter((x) => /\p{L}|\p{N}/u.test(x));
    return ((w[0]?.match(/[\p{L}\p{N}]/u)?.[0] ?? "") + (w[1]?.match(/[\p{L}\p{N}]/u)?.[0] ?? "")).toUpperCase() || "♪";
  }

  function hash(s: string): number {
    let h = 0;
    for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0;
    return Math.abs(h);
  }

  // --- following progress ---------------------------------------------------
  // By position in the plan: two playlists may share a name.
  const seen = new Map<number, number>();
  const finished = new Set<number>();
  let primed = false;
  let queue: Omit<Card, "id" | "arc" | "dy">[] = [];
  let seq = 0;

  $effect(() => {
    // Track every item's progress.
    const snap = items.map((it, i) => {
      const p = app.transferProgress[i];
      return { it, i, done: p?.done ?? 0, total: p?.total ?? 0, has: !!p };
    });
    untrack(() => follow(snap));
  });

  function follow(snap: { it: PlanItem; i: number; done: number; total: number; has: boolean }[]) {
    const ranges: { it: PlanItem; from: number; to: number; total: number }[] = [];
    let bursts = 0;
    for (const s of snap) {
      const prev = seen.get(s.i) ?? 0;
      if (s.done < prev) {
        seen.set(s.i, s.done);
        finished.delete(s.i);
        continue;
      }
      if (s.done > prev) {
        ranges.push({ it: s.it, from: prev, to: s.done, total: s.total });
        seen.set(s.i, s.done);
      }
      if (s.has && s.total > 0 && s.done >= s.total && !finished.has(s.i)) {
        finished.add(s.i);
        bursts++;
      }
    }
    // Mounted mid-run: take the current state as the baseline, fly nothing.
    if (!primed) {
      primed = true;
      return;
    }
    if (settled || motion.reduced) return;
    if (bursts && ytEl) fx.burst("done", ytEl, 14);

    const n = ranges.reduce((a, r) => a + (r.to - r.from), 0);
    if (!n) return;
    const k = Math.min(PER_TICK, n);
    for (let j = 0; j < k; j++) {
      // Evenly sampled positions, the last one always the newest song.
      let pos = Math.round(((j + 1) * n) / k) - 1;
      let r = ranges[0];
      for (const x of ranges) {
        r = x;
        const len = x.to - x.from;
        if (pos < len) break;
        pos -= len;
      }
      const song = songAt(r.it, r.from + pos, r.total);
      queue.push({
        ...song,
        initials: song.plain ? "" : initials(song.title),
        tone: TONES[hash(song.title + song.artist) % TONES.length],
        extra: j === k - 1 ? n - k : 0,
      });
    }
    if (queue.length > MAX_QUEUE) queue = queue.slice(-MAX_QUEUE);
    pump();
  }

  // --- spawning -------------------------------------------------------------
  let timer: ReturnType<typeof setTimeout> | null = null;

  function pump() {
    if (timer || !queue.length) return;
    tick();
  }

  function tick() {
    timer = null;
    if (settled || motion.reduced || !queue.length) {
      queue = [];
      return;
    }
    if (cards.length >= MAX_ON_STAGE) {
      timer = setTimeout(tick, 120);
      return;
    }
    const next = queue.shift()!;
    const id = ++seq;
    cards.push({ ...next, id, arc: 28 + (id % 3) * 9, dy: ((id % 3) - 1) * 9 });
    lift();
    if (queue.length) timer = setTimeout(tick, queue.length > 3 ? 170 : 300);
  }

  $effect(() => () => {
    if (timer) clearTimeout(timer);
    timer = null;
    queue = [];
  });

  /** Card flight: an arc from the left dock to the right, transform/opacity only. */
  function flight(c: Card) {
    return (node: HTMLElement) => untrack(() => launch(node, c));
  }

  function launch(node: HTMLElement, c: Card) {
    const lane = node.parentElement;
    const dx = Math.max(0, (lane?.clientWidth ?? 0) - node.offsetWidth);
    const frames: Keyframe[] = [];
    const steps = 10;
    for (let s = 0; s <= steps; s++) {
      const u = s / steps;
      const y = -c.arc * Math.sin(Math.PI * u);
      const rot = -Math.cos(Math.PI * u) * 4;
      const sc = 0.86 + 0.14 * Math.sin(Math.PI * u);
      frames.push({
        offset: u,
        transform: `translate(${(dx * u).toFixed(1)}px, ${y.toFixed(1)}px) rotate(${rot.toFixed(2)}deg) scale(${sc.toFixed(3)})`,
        opacity: u < 0.12 ? u / 0.12 : u > 0.86 ? Math.max(0, (1 - u) / 0.14) : 1,
      });
    }
    const anim = node.animate(frames, { duration: FLIGHT_MS, easing: "cubic-bezier(0.45, 0, 0.2, 1)", fill: "both" });
    anim.onfinish = () => {
      cards = cards.filter((x) => x.id !== c.id);
      arrive();
    };
    return () => {
      anim.onfinish = null;
      anim.cancel();
    };
  }

  /** The top card of the Spotify stack lifts as a song leaves. */
  function lift() {
    stackTopEl?.animate(
      [{ transform: "translate(0, 0)" }, { transform: "translate(5px, -4px)" }, { transform: "translate(0, 0)" }],
      { duration: 280, easing: "cubic-bezier(0.33, 1, 0.68, 1)" },
    );
  }

  let ringAnim: Animation | null = null;
  /** The YouTube Music dock answers each arrival with a small pulse. */
  function arrive(big = false) {
    if (motion.reduced) return;
    if (!big && ringAnim?.playState === "running") return;
    ringAnim = ringEl?.animate(
      [
        { transform: "scale(1)", opacity: big ? 0.8 : 0.55 },
        { transform: `scale(${big ? 1.16 : 1.07})`, opacity: 0 },
      ],
      { duration: big ? 700 : 480, easing: "cubic-bezier(0.1, 0.9, 0.2, 1)" },
    ) ?? null;
    faceEl?.animate([{ transform: "scale(1)" }, { transform: `scale(${big ? 1.06 : 1.025})` }, { transform: "scale(1)" }], {
      duration: big ? 520 : 260,
      easing: "cubic-bezier(0.33, 1, 0.68, 1)",
    });
  }

  // --- settling -------------------------------------------------------------
  let celebrated = false;
  $effect(() => {
    if (!settled || celebrated) return;
    celebrated = true;
    return untrack(() => {
      queue = [];
      if (timer) clearTimeout(timer);
      timer = null;
      if (motion.reduced) return;
      arrive(true);
      const again = setTimeout(() => arrive(true), 420);
      if (ytEl) fx.burst("done", ytEl, 64);
      return () => clearTimeout(again);
    });
  });
</script>

<section class={["stage", { settled, reduced: motion.reduced }]} aria-label={t("xfer.stage.label")} in:fly={{ y: -8, duration: dur(T.slow), easing: easeOut }} out:fade={{ duration: dur(T.med) }}>
  <div class="deck">
    <!-- Spotify: the library still waiting -->
    <div class="dock sp">
      <div class="dl">
        <span class="badge"><Icon name="music" size={13} stroke={2.2} /></span>
        <span class="dn">Spotify</span>
      </div>
      <div class="stack" aria-hidden="true">
        <span class="sc s3"></span>
        <span class="sc s2"></span>
        <span class="sc s1" bind:this={stackTopEl}>
          <span class="scv"></span>
          <span class="sl"><span></span><span></span></span>
        </span>
      </div>
      <div class="cnt">
        <span class="cn"><Num value={waiting} /></span>
        <span class="ct">{t("xfer.stage.waiting", { n: waiting })}</span>
      </div>
    </div>

    <!-- The flight lane -->
    <div class="lane" aria-hidden="true">
      <svg class="trail" viewBox="0 0 100 140" preserveAspectRatio="none">
        <path d="M 2 84 Q 50 20 98 84" vector-effect="non-scaling-stroke" />
      </svg>
      {#if motion.reduced}
        <span class="still"><Icon name="arrowRight" size={20} /></span>
      {/if}
      {#each cards as c (c.id)}
        <div class="card" style:--dy="{c.dy}px" style:--tone={c.tone} {@attach flight(c)}>
          <span class="cv">
            {#if c.plain || !c.initials}<Icon name="music" size={14} />{:else}{c.initials}{/if}
          </span>
          <span class="ctx">
            <span class="c1">{c.title}</span>
            {#if c.artist}<span class="c2">{c.artist}</span>{/if}
          </span>
          {#if c.extra > 0}<span class="more">+{num(c.extra)}</span>{/if}
        </div>
      {/each}
    </div>

    <!-- YouTube Music: songs moved -->
    <div class="dock yt" bind:this={ytEl}>
      <span class="ring" bind:this={ringEl} aria-hidden="true"></span>
      <div class="face" bind:this={faceEl}>
        <div class="dl">
          <span class="badge">
            <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0Zm11-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg>
          </span>
          <span class="dn">YouTube Music</span>
          {#if settled}
            <span class="won" in:fade={{ duration: dur(T.med) }}><Icon name="check" size={13} stroke={2.6} /></span>
          {/if}
        </div>
        <span class="big"><Num value={final ?? done} /></span>
        <span class="ct">{settled ? t("xfer.stage.added", { n: final ?? 0 }) : t("xfer.stage.moved", { n: done })}</span>
      </div>
    </div>
  </div>

  <!-- Now playing strip -->
  <div class="strip" aria-live="polite">
    <span class="nowl">{t("xfer.stage.now")}</span>
    {#if settled}
      <span class="ni ok"><Icon name="check" size={13} stroke={2.4} /></span>
      <span class="nn">{t("xfer.doneTitle")}</span>
    {:else}
      <span class={["ni", { liked: curKind === "liked" }]}><Icon name={curKind ? ICON[curKind] : "music"} size={13} /></span>
      {#key curName}
        <span class="nn" title={curName ?? ""} in:fly={{ y: 6, duration: dur(T.slow), easing: easeOut }}>{curName ?? "—"}</span>
      {/key}
      <span class="ns">{curStatus}</span>
    {/if}
    <span class="spacer"></span>
    {#if !settled}<span class="eta">{etaLine}</span>{/if}
    <span class="pct">{#if pctFirst}%{/if}<Num value={settled ? 100 : pct} />{#if !pctFirst}%{/if}</span>
  </div>
  <span class="prog" aria-hidden="true"><span class="pf" style:transform="scaleX({settled ? 1 : all ? Math.min(1, done / all) : 0})"></span></span>
</section>

<style>
  .stage {
    /* Platform accents: dock edges, badges, glows only. */
    --sp: #1db954;
    --yt: #ff0033;
    --lane: 140px;
    position: relative;
    flex: none;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
    background:
      radial-gradient(ellipse 34% 90% at 0% 50%, color-mix(in srgb, var(--sp) 8%, transparent), transparent),
      radial-gradient(ellipse 34% 90% at 100% 50%, color-mix(in srgb, var(--yt) 7%, transparent), transparent),
      var(--bg);
    overflow: hidden;
  }
  .deck {
    display: grid;
    grid-template-columns: 164px minmax(0, 1fr) 176px;
    align-items: center;
    gap: var(--s3);
    padding: var(--s4) var(--s4) var(--s2);
  }

  /* --- docks --- */
  .dock {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    min-width: 0;
    height: 128px;
    padding: var(--s3) var(--s3) var(--s3) var(--s4);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
  }
  .dock::before {
    content: "";
    position: absolute;
    top: 12px;
    bottom: 12px;
    width: 3px;
    border-radius: 3px;
  }
  .dock.sp::before {
    left: -1px;
    background: var(--sp);
  }
  .dock.yt {
    padding: var(--s3) var(--s4) var(--s3) var(--s3);
  }
  .dock.yt::before {
    right: -1px;
    background: var(--yt);
  }
  .dl {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    font-size: var(--fs-sm);
    font-weight: 600;
  }
  .dn {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    flex: none;
    border-radius: 50%;
  }
  .sp .badge {
    background: color-mix(in srgb, var(--sp) 16%, transparent);
    color: var(--sp);
  }
  .yt .badge {
    background: var(--yt);
    color: #fff;
  }
  .won {
    display: grid;
    place-items: center;
    margin-left: auto;
    color: var(--ok);
  }
  .cnt {
    display: flex;
    flex-direction: column;
    margin-top: auto;
  }
  .cn {
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    line-height: 24px;
    font-variant-numeric: tabular-nums;
  }
  .ct {
    font-size: var(--fs-xs);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* The library stack: three cards fanned back. */
  .stack {
    position: relative;
    height: 36px;
    margin-left: 2px;
  }
  .sc {
    position: absolute;
    left: 0;
    top: 0;
    width: 96px;
    height: 30px;
    border: 1px solid var(--line-2);
    border-radius: var(--r);
    background: var(--surface-2);
  }
  .sc.s3 {
    transform: translate(10px, 6px);
    opacity: 0.5;
  }
  .sc.s2 {
    transform: translate(5px, 3px);
    opacity: 0.75;
  }
  .sc.s1 {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 6px;
    background: var(--surface);
    box-shadow: var(--shadow-xs);
  }
  .scv {
    width: 18px;
    height: 18px;
    flex: none;
    border-radius: var(--r-xs);
    background: color-mix(in srgb, var(--sp) 22%, var(--surface-3));
  }
  .sl {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 4px;
  }
  .sl span {
    height: 3px;
    border-radius: 2px;
    background: var(--line-2);
  }
  .sl span + span {
    width: 60%;
  }

  .face {
    display: flex;
    flex-direction: column;
    height: 100%;
    transform-origin: 50% 60%;
  }
  .big {
    margin-top: auto;
    font-family: var(--font-display);
    font-size: var(--fs-3xl);
    line-height: 44px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .ring {
    position: absolute;
    inset: -1px;
    border: 2px solid var(--yt);
    border-radius: var(--r-lg);
    opacity: 0;
    pointer-events: none;
  }
  .settled .dock.yt {
    border-color: color-mix(in srgb, var(--yt) 35%, var(--line));
    box-shadow: 0 0 24px -6px color-mix(in srgb, var(--yt) 45%, transparent);
  }

  /* --- lane --- */
  .lane {
    position: relative;
    height: var(--lane);
    min-width: 0;
  }
  .trail {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .trail path {
    fill: none;
    stroke: var(--line-3);
    stroke-width: 1.5;
    stroke-dasharray: 2 7;
    stroke-linecap: round;
    opacity: 0.8;
  }
  .settled .trail path {
    opacity: 0.4;
  }
  .still {
    position: absolute;
    left: 50%;
    top: 50px;
    transform: translateX(-50%);
    color: var(--muted);
  }
  .card {
    position: absolute;
    left: 0;
    top: calc(84px - 22px + var(--dy, 0px));
    display: flex;
    align-items: center;
    gap: 8px;
    width: 188px;
    height: 44px;
    padding: 6px 10px 6px 6px;
    border: 1px solid var(--line-2);
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
    opacity: 0;
    will-change: transform, opacity;
    pointer-events: none;
  }
  .cv {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: var(--r-sm);
    background: color-mix(in srgb, var(--tone) 18%, var(--surface));
    color: var(--tone);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.02em;
  }
  .ctx {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 16px;
  }
  .c1,
  .c2 {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .c1 {
    font-size: var(--fs-sm);
    font-weight: 600;
  }
  .c2 {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .more {
    position: absolute;
    top: -8px;
    right: -6px;
    padding: 0 6px;
    height: 18px;
    line-height: 18px;
    border-radius: 99px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }

  /* --- strip --- */
  .strip {
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
    height: 40px;
    padding: 0 var(--s4) var(--s1);
    font-size: var(--fs-sm);
  }
  .nowl {
    flex: none;
    color: var(--muted);
  }
  .ni {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: var(--r-xs);
    background: var(--bg-2);
    color: var(--muted);
  }
  .ni.liked {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .ni.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .nn {
    min-width: 0;
    flex: 0 1 auto;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ns {
    min-width: 0;
    flex: 0 2 auto;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ns::before {
    content: "·";
    margin-right: var(--s2);
  }
  .spacer {
    flex: 1;
  }
  .eta {
    flex: none;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .pct {
    flex: none;
    min-width: 56px;
    text-align: right;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-variant-numeric: tabular-nums;
  }
  .prog {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--line);
  }
  .pf {
    position: absolute;
    inset: 0;
    background: var(--accent);
    transform-origin: 0 50%;
    transition: transform 0.6s var(--ease);
  }
  .settled .pf {
    background: var(--ok);
  }

  @media (max-width: 1180px) {
    .deck {
      grid-template-columns: 140px minmax(0, 1fr) 150px;
    }
    .big {
      font-size: var(--fs-2xl);
    }
  }
  @media (max-height: 760px) {
    .stage {
      --lane: 112px;
    }
    .dock {
      height: 104px;
    }
    .stack {
      display: none;
    }
    .card {
      top: calc(70px - 22px + var(--dy, 0px));
    }
  }
</style>
