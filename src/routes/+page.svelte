<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { dur, easeEnter, easeOut, popIn, popOut, T } from "$lib/motion.svelte";
  import { app, STEPS } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import Icon from "$lib/components/Icon.svelte";
  import Toasts from "$lib/components/Toasts.svelte";
  import StepSource from "$lib/components/StepSource.svelte";
  import StepTarget from "$lib/components/StepTarget.svelte";
  import StepSelect from "$lib/components/StepSelect.svelte";
  import StepMatch from "$lib/components/StepMatch.svelte";
  import StepTransfer from "$lib/components/StepTransfer.svelte";
  import ReportView from "$lib/components/ReportView.svelte";
  import UpdateBanner from "$lib/components/UpdateBanner.svelte";
  import WhatsNew from "$lib/components/WhatsNew.svelte";
  import { whatsNew } from "$lib/whatsnew.svelte";
  import { theme, type ThemePref } from "$lib/theme.svelte";
  const THEMES: { id: ThemePref; k: Key }[] = [
    { id: "system", k: "settings.theme.system" },
    { id: "light", k: "settings.theme.light" },
    { id: "dark", k: "settings.theme.dark" },
  ];
  import { updater } from "$lib/updater.svelte";
  import { t, i18n, LOCALES, type Key } from "$lib/i18n/index.svelte";

  const HEAD: { title: Key; sub: Key }[] = [
    { title: "head.source", sub: "head.source.sub" },
    { title: "head.target", sub: "head.target.sub" },
    { title: "head.select", sub: "head.select.sub" },
    { title: "head.match", sub: "head.match.sub" },
    { title: "head.transfer", sub: "head.transfer.sub" },
  ];
  const NEXT: Key[] = ["next.source", "next.target", "next.select", "next.match"];

  let settingsOpen = $state(false);
  let settingsEl: HTMLElement | undefined = $state();

  function onWindowClick(e: MouseEvent) {
    if (settingsOpen && settingsEl && !settingsEl.contains(e.target as Node)) settingsOpen = false;
  }
  function onWindowKey(e: KeyboardEvent) {
    if (e.key === "Escape") settingsOpen = false;
  }

  let main: HTMLElement | undefined = $state();

  // --- motion ---------------------------------------------------------------
  // The main panel glides in from the side the user is moving towards.
  let dir = 1;
  let prevStep = app.step;
  $effect.pre(() => {
    const s = app.step;
    dir = s >= prevStep ? 1 : -1;
    prevStep = s;
  });
  // Pages slide in fully opaque over 250 ms (Fluent page transition); the
  // header follows with a short fade.
  function pageIn(node: Element) {
    return app.view === "report"
      ? fly(node, { y: 12, opacity: 1, duration: dur(T.slow), easing: easeEnter })
      : fly(node, { x: dir * 24, opacity: 1, duration: dur(T.slow), easing: easeEnter });
  }
  function headIn(node: Element) {
    return fly(node, { y: 4, duration: dur(T.med), easing: easeOut });
  }

  // A single highlight slides between sidebar steps instead of each step
  // switching its own background.
  let navEl: HTMLElement | undefined = $state();
  let ind = $state({ y: 0, h: 0, on: false });
  let indReady = $state(false);
  function placeIndicator() {
    const el = navEl?.querySelector<HTMLElement>(".step.active");
    if (!el) {
      ind.on = false;
      return;
    }
    ind = { y: el.offsetTop, h: el.offsetHeight, on: true };
  }
  $effect(() => {
    void app.view;
    void app.step;
    void i18n.locale;
    void app.listening;
    placeIndicator();
    if (!indReady) requestAnimationFrame(() => (indReady = true));
  });

  onMount(() => {
    api
      .ytmStatus()
      .then((a) => {
        app.ytm = a;
      })
      .catch(() => {});
    void updater.init();
    void whatsNew.init();
  });

  const updLine = $derived.by(() => {
    switch (updater.status) {
      case "checking":
        return t("upd.checking");
      case "uptodate":
        return t("upd.uptodate");
      case "error":
        return updater.version ? "" : t("upd.checkFailed");
      default:
        return "";
    }
  });

  function goto(i: number) {
    if (!app.canEnter(i)) return;
    app.go(i);
    main?.scrollTo({ top: 0 });
  }

  const nextLabel = $derived(app.step < 4 ? t(NEXT[app.step]) : "");
  const canNext = $derived(app.step < 4 && app.canEnter(app.step + 1));
  const nextHint = $derived.by(() => {
    if (canNext) return "";
    switch (app.step) {
      case 0:
        return t("hint.source");
      case 1:
        return t("hint.target");
      case 2:
        return t("hint.select");
      case 3:
        return app.matching ? t("hint.matching") : t("hint.match");
      default:
        return "";
    }
  });

  const likedCount = $derived(app.library?.liked.length ?? 0);
  const plCount = $derived(app.library?.playlists.length ?? 0);
  const albumCount = $derived(app.library?.albums?.length ?? 0);
  const spotifyLine = $derived(
    albumCount > 0
      ? t("side.spotifyStatAlbums", { liked: likedCount, lists: plCount, albums: albumCount })
      : t("side.spotifyStat", { liked: likedCount, lists: plCount }),
  );
  const busy = $derived(app.matching || app.transferring);

  function isDone(i: number) {
    if (i === app.step) return false;
    if (i === 4) return !!app.report;
    return i < app.step || (i < app.reached && app.canEnter(i + 1));
  }
</script>

<div class="shell">
  <aside class="side">
    <div class="brand">
      <svg class="logo" viewBox="0 0 40 40" aria-hidden="true">
        <defs>
          <linearGradient id="nakil-lg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#3ed49b" />
            <stop offset="0.45" stop-color="#4fb8e8" />
            <stop offset="0.7" stop-color="#9f8cff" />
            <stop offset="1" stop-color="#f2617a" />
          </linearGradient>
        </defs>
        <rect width="40" height="40" rx="11" fill="url(#nakil-lg)" />
        <circle cx="12" cy="20" r="4.2" fill="#1c1b18" />
        <path
          d="M18 20h10m-4.6-4.8L28.2 20l-4.8 4.8"
          fill="none"
          stroke="#1c1b18"
          stroke-width="3"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      <div>
        <div class="name">Nakil</div>
        <div class="tag">{t("app.tagline")}</div>
      </div>
    </div>

    <nav aria-label={t("nav.steps")} bind:this={navEl}>
      <div
        class="ind"
        class:on={ind.on}
        class:ready={indReady}
        style:height="{ind.h}px"
        style:transform="translateY({ind.y}px)"
        aria-hidden="true"
      ></div>
      <ol class="steps">
        {#each STEPS as s, i (s.id)}
          {@const done = isDone(i)}
          {@const enabled = app.canEnter(i) && i <= app.reached + 1}
          <li>
            <button
              class="step"
              class:active={app.view === "wizard" && app.step === i}
              class:done
              disabled={!enabled || (busy && app.step !== i)}
              aria-current={app.view === "wizard" && app.step === i ? "step" : undefined}
              onclick={() => goto(i)}
            >
              <span class="dot">
                {#if done}
                  <Icon name="check" size={13} stroke={2.6} />
                {:else}
                  {i + 1}
                {/if}
              </span>
              <span class="txt">
                <span class="l">{t(s.label)}</span>
                <span class="h">{t(s.hint)}</span>
              </span>
            </button>
          </li>
        {/each}
      </ol>
      <div class="sep" role="presentation"></div>
      <button
        class="step extra"
        class:active={app.view === "report"}
        aria-current={app.view === "report" ? "page" : undefined}
        disabled={busy}
        onclick={() => (app.view = "report")}
      >
        <span class="dot"><Icon name="chart" size={14} /></span>
        <span class="txt">
          <span class="l">{t("nav.report")}</span>
          <span class="h">{app.listening ? t("nav.report.ready") : t("nav.report.hint")}</span>
        </span>
      </button>
    </nav>

    <UpdateBanner {busy} />

    <div class="status">
      <div class="conn" class:on={!!app.library}>
        <span class="led"></span>
        <div class="cw">
          <div class="ct">Spotify</div>
          <div class="cs" title={app.library ? spotifyLine : undefined}>
            {#if app.library}
              {spotifyLine}
            {:else}
              {t("side.noSource")}
            {/if}
          </div>
        </div>
      </div>
      <div class="conn" class:on={!!app.ytm}>
        <span class="led"></span>
        <div class="cw">
          <div class="ct">YouTube Music</div>
          <div class="cs">{app.ytm ? (app.ytm.name ?? app.ytm.handle ?? t("side.connected")) : t("side.notConnected")}</div>
        </div>
      </div>
      <div class="sfoot">
        {#if !api.isTauri}
          <span class="demo" title={t("side.demoHint")}>{t("side.demo")}</span>
        {/if}
        <div class="spacer"></div>
        <button class="ver" onclick={() => whatsNew.show()} aria-label={t("wn.open")} title={t("wn.open")}>
          v{whatsNew.version}
        </button>
        <div class="settings" bind:this={settingsEl}>
          <button
            class="btn sm ghost icon"
            onclick={() => (settingsOpen = !settingsOpen)}
            aria-expanded={settingsOpen}
            aria-haspopup="true"
            aria-label={t("settings.title")}
            title={t("settings.title")}
          >
            <Icon name="gear" size={17} />
          </button>
          {#if settingsOpen}
            <div class="menu" role="group" aria-label={t("settings.title")} in:popIn out:popOut>
              <div class="mh"><Icon name="globe" size={14} /> {t("settings.language")}</div>
              {#each LOCALES as l (l.id)}
                <button
                  class="mi"
                  class:on={i18n.locale === l.id}
                  aria-pressed={i18n.locale === l.id}
                  onclick={() => {
                    i18n.set(l.id);
                    settingsOpen = false;
                  }}
                >
                  {l.label}
                  {#if i18n.locale === l.id}<Icon name="check" size={14} stroke={2.4} />{/if}
                </button>
              {/each}
              <div class="msep" role="presentation"></div>
              <div class="mh"><Icon name="moon" size={14} /> {t("settings.theme")}</div>
              <div class="seg3" role="radiogroup" aria-label={t("settings.theme")}>
                {#each THEMES as th (th.id)}
                  <button
                    class="s3"
                    class:on={theme.pref === th.id}
                    role="radio"
                    aria-checked={theme.pref === th.id}
                    onclick={() => theme.set(th.id)}
                  >
                    {t(th.k)}
                  </button>
                {/each}
              </div>
              {#if api.isTauri}
                <div class="msep" role="presentation"></div>
                <div class="mh"><Icon name="refresh" size={14} /> {t("upd.title")}</div>
                <button
                  class="mi"
                  disabled={updater.status === "checking" || updater.status === "downloading"}
                  onclick={() => {
                    if (updater.version && updater.status === "available") updater.dismissed = false;
                    else void updater.check(true);
                  }}
                >
                  {updater.version && updater.status === "available" ? t("upd.available", { v: updater.version }) : t("upd.check")}
                </button>
                <div class="mnote" aria-live="polite">
                  {updLine || (updater.current ? t("upd.current", { v: updater.current }) : "")}
                </div>
              {/if}
            </div>
          {/if}
        </div>
      </div>
    </div>
  </aside>

  <section class="main">
    <header class="head">
      {#key app.view + app.step}
        <div in:headIn>
          {#if app.view === "report"}
            <h1>{t("rep.title")}</h1>
            <p class="sub">{t("rep.sub")}</p>
          {:else}
            <h1>{t(HEAD[app.step].title)}</h1>
            <p class="sub">{t(HEAD[app.step].sub)}</p>
          {/if}
        </div>
      {/key}
    </header>

    <div class="content" bind:this={main}>
      {#key app.view + app.step}
        <div class="page" in:pageIn>
          {#if app.view === "report"}
            <ReportView />
          {:else if app.step === 0}
            <StepSource />
          {:else if app.step === 1}
            <StepTarget />
          {:else if app.step === 2}
            <StepSelect />
          {:else if app.step === 3}
            <StepMatch />
          {:else}
            <StepTransfer />
          {/if}
        </div>
      {/key}
    </div>

    {#if app.view === "report"}
      <footer class="foot">
        <button class="btn ghost" onclick={() => (app.view = "wizard")}>
          <Icon name="arrowLeft" size={16} /> {t("rep.back")}
        </button>
      </footer>
    {:else}
      <footer class="foot">
        <button class="btn ghost" onclick={() => goto(app.step - 1)} disabled={app.step === 0 || busy}>
          <Icon name="arrowLeft" size={16} /> {t("common.back")}
        </button>
        <div class="spacer"></div>
        {#if app.step < 4}
          {#if nextHint}{#key nextHint}<span class="hint" in:headIn>{nextHint}</span>{/key}{/if}
          <button class="btn primary" onclick={() => goto(app.step + 1)} disabled={!canNext}>
            {nextLabel}
            <Icon name="arrowRight" size={16} stroke={2.2} />
          </button>
        {/if}
      </footer>
    {/if}
  </section>
</div>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKey} onresize={placeIndicator} />

<Toasts />
<WhatsNew />

<style>
  .shell {
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
    height: 100vh;
  }

  /* --- sidebar --- */
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--s6);
    padding: var(--s5) var(--s3) var(--s3);
    background: var(--bg-2);
    border-right: 1px solid var(--line);
    min-height: 0;
    overflow-y: auto;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 var(--s2);
  }
  .logo {
    width: 32px;
    height: 32px;
    flex: none;
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: var(--fs-lg);
    letter-spacing: -0.01em;
    line-height: 1.2;
  }
  .tag {
    font-size: var(--fs-xs);
    color: var(--muted);
  }

  nav {
    position: relative;
  }
  .ind {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    border-radius: var(--r);
    background: var(--surface);
    box-shadow: 0 0 0 1px var(--line), var(--shadow-xs);
    opacity: 0;
    pointer-events: none;
    will-change: transform;
  }
  .ind.on {
    opacity: 1;
  }
  .ind.ready {
    transition:
      transform var(--t-slow) var(--ease-move),
      height var(--t-slow) var(--ease-move),
      opacity var(--t) var(--ease);
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .step {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: var(--s2);
    border: 0;
    border-radius: var(--r);
    background: transparent;
    color: var(--text-2);
    font: inherit;
    text-align: left;
    cursor: pointer;
    position: relative;
    z-index: 1;
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t) var(--ease),
      transform var(--t) var(--ease);
  }
  .step:hover:not(:disabled):not(.active) {
    background: var(--hover);
  }
  .step:active:not(:disabled) {
    transform: scale(0.98);
    transition-duration: 60ms;
  }
  .step:disabled {
    cursor: default;
    color: var(--faint);
  }
  .step.active {
    color: var(--text);
  }
  .dot {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 50%;
    font-size: var(--fs-xs);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    color: inherit;
    transition:
      background-color var(--t) var(--ease),
      box-shadow var(--t) var(--ease),
      color var(--t) var(--ease);
  }
  .step.active .dot {
    box-shadow: none;
    background: var(--accent);
    color: var(--on-accent);
  }
  .step.done .dot {
    box-shadow: none;
    color: var(--ok);
    background: var(--ok-soft);
  }
  .txt {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
    min-width: 0;
  }
  .l {
    font-weight: 600;
    font-size: var(--fs-md);
  }
  .h {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .step:disabled .h {
    color: var(--faint);
  }

  .status {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: var(--s1);
    padding-top: var(--s3);
    border-top: 1px solid var(--line);
  }
  .conn {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 6px var(--s2);
  }
  .cw {
    min-width: 0;
  }
  .led {
    width: 8px;
    height: 8px;
    margin-top: 6px;
    border-radius: 50%;
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--faint);
    flex: none;
    transition:
      background-color var(--t-slow) var(--ease),
      box-shadow var(--t-slow) var(--ease);
  }
  .conn.on .led {
    background: var(--ok);
    box-shadow: none;
  }
  .ct {
    font-size: var(--fs-sm);
    font-weight: 600;
  }
  .cs {
    font-size: var(--fs-xs);
    color: var(--muted);
    overflow: hidden;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    font-variant-numeric: tabular-nums;
  }
  .sfoot {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: var(--s1) 0 0 var(--s1);
  }
  .ver {
    height: 22px;
    padding: 0 var(--s2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--faint);
    font: inherit;
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .ver:hover {
    background: var(--hover);
    color: var(--text-2);
  }
  .demo {
    font-size: var(--fs-xs);
    color: var(--warn);
  }
  .settings {
    position: relative;
  }
  .icon {
    width: 28px;
    padding: 0;
  }
  .menu {
    position: absolute;
    bottom: calc(100% + 6px);
    right: 0;
    z-index: 40;
    min-width: 192px;
    padding: var(--s1);
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: var(--shadow-pop);
    transform-origin: bottom right;
  }
  .mh {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px var(--s2) var(--s1);
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--muted);
  }
  .mi {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    padding: 0 var(--s2);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: var(--fs-md);
    cursor: pointer;
    text-align: left;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft);
  }
  .mi:hover {
    background: var(--hover);
    color: var(--text);
  }
  .mi.on {
    color: var(--text);
    font-weight: 600;
  }
  .mi.on :global(svg) {
    color: var(--accent);
  }
  .mi:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .seg3 {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 2px;
    margin: 0 var(--s1) var(--s1);
    padding: 2px;
    border-radius: var(--r);
    background: var(--bg-2);
  }
  .s3 {
    height: 26px;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft);
  }
  .s3:hover {
    color: var(--text);
  }
  .s3.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
    box-shadow: var(--shadow-xs);
  }
  .msep {
    height: 1px;
    margin: var(--s1) var(--s1);
    background: var(--line);
  }
  .mnote {
    padding: 2px var(--s2) 6px;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .sep {
    height: 1px;
    margin: var(--s3) var(--s2);
    background: var(--line);
  }

  /* --- main --- */
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .head {
    padding: var(--s8) var(--s8) var(--s5);
  }
  h1 {
    font-size: var(--fs-xl);
    line-height: 28px;
  }
  .sub {
    margin-top: var(--s1);
    color: var(--muted);
    max-width: 680px;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 var(--s8) var(--s8);
    scrollbar-gutter: stable;
  }
  .page {
    max-width: 960px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: var(--s3);
    height: 64px;
    flex: none;
    padding: 0 var(--s8);
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
  .spacer {
    flex: 1;
  }
  .hint {
    font-size: var(--fs-sm);
    color: var(--muted);
  }

  @media (max-width: 1000px) {
    .shell {
      grid-template-columns: 216px minmax(0, 1fr);
    }
    .head,
    .content,
    .foot {
      padding-left: var(--s6);
      padding-right: var(--s6);
    }
  }
</style>
