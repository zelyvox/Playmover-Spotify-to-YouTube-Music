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
  import UpdateScreen from "$lib/components/UpdateScreen.svelte";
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

  // A single pill slides between the steps in the top bar instead of each
  // step switching its own background.
  let navEl: HTMLElement | undefined = $state();
  let ind = $state({ x: 0, w: 0, on: false });
  let indReady = $state(false);
  function placeIndicator() {
    const el = navEl?.querySelector<HTMLElement>(".step.active");
    if (!el) {
      ind.on = false;
      return;
    }
    ind = { x: el.offsetLeft, w: el.offsetWidth, on: true };
  }
  // Labels collapse on narrow windows; keep the pill under the current step.
  $effect(() => {
    const list = navEl?.querySelector(".steps");
    if (!list || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => placeIndicator());
    ro.observe(list);
    return () => ro.disconnect();
  });
  function showView(v: "wizard" | "report") {
    app.view = v;
    main?.scrollTo({ top: 0 });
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
  <header class="top">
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
      <span class="name">Nakil</span>
    </div>

    <nav aria-label={t("nav.steps")} bind:this={navEl}>
      <div
        class={["ind", { on: ind.on, ready: indReady }]}
        style:width="{ind.w}px"
        style:transform="translateX({ind.x}px)"
        aria-hidden="true"
      ></div>
      <ol class="steps">
        {#each STEPS as s, i (s.id)}
          {const done = $derived(isDone(i))}
          {const enabled = $derived(app.canEnter(i) && i <= app.reached + 1)}
          <li>
            <button
              class={["step", { active: app.view === "wizard" && app.step === i, done }]}
              disabled={!enabled || (busy && app.step !== i)}
              aria-current={app.view === "wizard" && app.step === i ? "step" : undefined}
              title={t(s.hint)}
              onclick={() => goto(i)}
            >
              <span class="dot">
                {#if done}
                  <Icon name="check" size={11} stroke={3} />
                {:else}
                  {i + 1}
                {/if}
              </span>
              <span class="l">{t(s.label)}</span>
            </button>
          </li>
        {/each}
      </ol>
    </nav>

    <div class="tools">
      <button
        class={["tool", { on: app.view === "report" }]}
        aria-current={app.view === "report" ? "page" : undefined}
        disabled={busy}
        title={app.listening ? t("nav.report.ready") : t("nav.report.hint")}
        onclick={() => showView("report")}
      >
        <Icon name="chart" size={15} />
        <span>{t("nav.report")}</span>
      </button>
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
            <div class="mh"><Icon name="user" size={14} /> {t("settings.accounts")}</div>
            <div class="acct">
              <span class={["led", { on: !!app.library }]}></span>
              <div class="cw">
                <div class="ct">Spotify</div>
                <div class="cs">{app.library ? spotifyLine : t("side.noSource")}</div>
              </div>
            </div>
            <div class="acct">
              <span class={["led", { on: !!app.ytm }]}></span>
              <div class="cw">
                <div class="ct">YouTube Music</div>
                <div class="cs">{app.ytm ? (app.ytm.name ?? app.ytm.handle ?? t("side.connected")) : t("side.notConnected")}</div>
              </div>
            </div>
            <div class="msep" role="presentation"></div>
            <div class="mh"><Icon name="globe" size={14} /> {t("settings.language")}</div>
            {#each LOCALES as l (l.id)}
              <button
                class={["mi", { on: i18n.locale === l.id }]}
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
                  class={["s3", { on: theme.pref === th.id }]}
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
            {:else}
              <div class="msep" role="presentation"></div>
              <div class="mnote demo" title={t("side.demoHint")}>{t("side.demo")}</div>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  </header>

  <div class="content" bind:this={main}>
    <div class="col">
      <UpdateBanner {busy} />
      <header class="head">
        {#key app.view + app.step}
          <div in:headIn>
            {#if app.view === "report"}
              <h1>{t("rep.title")}</h1>
              <p class="sub">{t("rep.sub")}</p>
            {:else}
              <h1>{t(HEAD[app.step].title)}</h1>
              <p class="sub">{t(app.step === 4 && app.report ? "head.transfer.subDone" : HEAD[app.step].sub)}</p>
            {/if}
          </div>
        {/key}
      </header>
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
  </div>

  <footer class="foot">
    <div class="col fr">
      {#if app.view === "report"}
        <button class="btn ghost" onclick={() => showView("wizard")}>
          <Icon name="arrowLeft" size={16} /> {t("rep.back")}
        </button>
      {:else}
        <button class={["btn ghost", { gone: app.step === 0 }]} onclick={() => goto(app.step - 1)} disabled={app.step === 0 || busy}>
          <Icon name="arrowLeft" size={16} /> {t("common.back")}
        </button>
        <div class="spacer"></div>
        {#if app.step < 4}
          {#if nextHint}{#key nextHint}<span class="hint" in:headIn>{nextHint}</span>{/key}
          {:else if app.step === 2}
            <span class="hint sum">
              {t("sel.footer", {
                lists: t("sel.summaryLists", { n: app.selectionCount }),
                tracks: t("sel.summaryTracks", { n: app.selectedTracks.length }),
              })}
            </span>
          {/if}
          <button class="btn primary" onclick={() => goto(app.step + 1)} disabled={!canNext}>
            {nextLabel}
            <Icon name="arrowRight" size={16} stroke={2.2} />
          </button>
        {:else if app.startTransfer && !app.report && !app.transferring}
          <button class="btn primary" onclick={() => app.startTransfer?.()} disabled={updater.status === "downloading"}>
            {t("xfer.start")}
            <Icon name="arrowRight" size={16} stroke={2.2} />
          </button>
        {:else if app.report && app.listening}
          <button class="btn" onclick={() => showView("report")}>
            <Icon name="chart" size={16} /> {t("nav.report")}
          </button>
        {/if}
      {/if}
    </div>
  </footer>
</div>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKey} onresize={placeIndicator} />

<Toasts />
<WhatsNew />
<UpdateScreen {busy} />

<style>
  .shell {
    display: grid;
    grid-template-rows: 56px minmax(0, 1fr) 64px;
    height: 100vh;
  }

  /* --- top bar --- */
  .top {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: var(--s4);
    padding: 0 var(--s4);
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .logo {
    width: 26px;
    height: 26px;
    flex: none;
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: var(--fs-lg);
    letter-spacing: -0.02em;
  }

  nav {
    position: relative;
  }
  .ind {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    border-radius: 999px;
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
      width var(--t-slow) var(--ease-move),
      opacity var(--t) var(--ease);
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    gap: 2px;
  }
  .step {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 32px;
    padding: 0 var(--s3) 0 6px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    font-weight: 500;
    white-space: nowrap;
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
    color: var(--text);
  }
  .step:active:not(:disabled) {
    transform: scale(0.97);
    transition-duration: 60ms;
  }
  .step:disabled {
    cursor: default;
    color: var(--faint);
  }
  .step.active {
    color: var(--text);
    font-weight: 600;
  }
  .step.done {
    color: var(--text-2);
  }
  .dot {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    flex: none;
    border-radius: 50%;
    font-size: 11px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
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
    background: var(--ok-soft);
    color: var(--ok);
  }

  .tools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--s1);
  }
  .tool {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .tool:hover:not(:disabled) {
    background: var(--hover);
    color: var(--text);
  }
  .tool:active:not(:disabled) {
    transform: scale(0.97);
    transition-duration: 60ms;
  }
  .tool.on {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .tool:disabled {
    color: var(--faint);
    cursor: default;
  }
  .ver {
    height: 28px;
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
  .settings {
    position: relative;
  }
  .icon {
    width: 28px;
    padding: 0;
  }
  .menu {
    position: absolute;
    top: calc(100% + 12px);
    right: 0;
    z-index: 40;
    width: 244px;
    padding: var(--s1);
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: var(--shadow-pop);
    transform-origin: top right;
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
  .acct {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: var(--s1) var(--s2);
  }
  .cw {
    min-width: 0;
  }
  .led {
    width: 8px;
    height: 8px;
    margin-top: 6px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--faint);
    flex: none;
  }
  .led.on {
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
    font-variant-numeric: tabular-nums;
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
    margin: var(--s1);
    background: var(--line);
  }
  .mnote {
    padding: 2px var(--s2) 6px;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .mnote.demo {
    color: var(--warn);
  }

  /* --- centred column --- */
  .content {
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable both-edges;
  }
  .col {
    width: 100%;
    max-width: var(--col);
    margin: 0 auto;
    padding: 0 var(--s6);
  }
  .content .col {
    padding-top: var(--s8);
    padding-bottom: var(--s10);
  }
  .head {
    text-align: center;
    margin-bottom: var(--s8);
  }
  h1 {
    font-size: var(--fs-xl);
    line-height: 30px;
    letter-spacing: -0.02em;
  }
  .sub {
    margin: var(--s2) auto 0;
    color: var(--muted);
    max-width: 520px;
    text-wrap: balance;
  }

  .foot {
    display: flex;
    align-items: center;
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
  .fr {
    display: flex;
    align-items: center;
    gap: var(--s3);
  }
  .spacer {
    flex: 1;
  }
  .gone {
    visibility: hidden;
  }
  .hint {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .hint.sum {
    font-variant-numeric: tabular-nums;
  }

  /* Narrow window: the active step keeps its label, the others show numbers. */
  @media (max-width: 1000px) {
    .tool span {
      display: none;
    }
  }
  @media (max-width: 860px) {
    .step:not(.active) .l {
      display: none;
    }
    .step:not(.active) {
      padding-right: 6px;
    }
  }
</style>
