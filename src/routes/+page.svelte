<script lang="ts">
  import { onMount } from "svelte";
  import { fade, fly } from "svelte/transition";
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
  import MusicField from "$lib/components/MusicField.svelte";
  import Eq from "$lib/components/Eq.svelte";
  import { fx } from "$lib/fx.svelte";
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
    if (e.key === "Escape") {
      settingsOpen = false;
      if (!leaving) leave = null;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && hasSearch) {
      e.preventDefault();
      searchEl?.focus();
      searchEl?.select();
    }
  }

  // The title-bar search filters the list on the selection step (Argus keeps
  // one search in the title bar); elsewhere it rests, dimmed.
  let searchEl: HTMLInputElement | undefined = $state();
  const hasSearch = $derived(app.view === "wizard" && app.step === 2);
  // Pages that use the whole window instead of the centred column.
  const wide = $derived(app.view === "report" || app.step >= 2);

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

  // One underline slides between the tabs (Argus), centred under the
  // active tab's label.
  let navEl: HTMLElement | undefined = $state();
  let ind = $state({ x: 0, w: 0, on: false });
  let indReady = $state(false);
  function placeIndicator() {
    const el = navEl?.querySelector<HTMLElement>(".step.active");
    if (!el) {
      ind.on = false;
      return;
    }
    const w = 16;
    const x = el.getBoundingClientRect().left - (navEl?.getBoundingClientRect().left ?? 0);
    ind = { x: x + el.offsetWidth / 2 - w / 2, w, on: true };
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
    if (busy && v !== app.view) {
      leave = { view: v };
      return;
    }
    app.view = v;
    main?.scrollTo({ top: 0 });
  }

  // Leaving a running match or transfer asks first (operator, 2026-12-21):
  // on yes the job is cancelled and the app moves on; what is done stays.
  let leave = $state<{ step?: number; view?: "wizard" | "report" } | null>(null);
  let leaving = $state(false);
  const leaveKind = $derived(app.transferring ? "transfer" : "match");
  async function confirmLeave() {
    const to = leave;
    const id = app.transferJobId ?? app.matchJobId;
    leaving = true;
    try {
      if (id) await api.cancelJob(id);
    } catch (e) {
      app.error(e);
    }
    leaving = false;
    leave = null;
    if (!to) return;
    if (to.view) app.view = to.view;
    if (to.step !== undefined && app.canEnter(to.step)) {
      app.view = "wizard";
      app.go(to.step);
    }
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
    if (busy && (i !== app.step || app.view !== "wizard")) {
      leave = { step: i };
      return;
    }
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
  // The music field flows a little faster while a long job runs.
  $effect(() => {
    fx.busy = app.matching || app.transferring;
  });

  function isDone(i: number) {
    if (i === app.step) return false;
    if (i === 4) return !!app.report;
    return i < app.step || (i < app.reached && app.canEnter(i + 1));
  }
</script>

<MusicField />

<div class="shell">
  <!-- Title row (Argus): brand, a centred search, the tools. -->
  <header class="title">
    <div class="brand">
      <svg class={["logo", { busy }]} viewBox="0 0 40 40" aria-hidden="true">
        <defs>
          <linearGradient id="nakil-lg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#3ed49b" />
            <stop offset="0.45" stop-color="#4fb8e8" />
            <stop offset="0.7" stop-color="#9f8cff" />
            <stop offset="1" stop-color="#f2617a" />
          </linearGradient>
        </defs>
        <rect width="40" height="40" rx="10" fill="url(#nakil-lg)" />
        <circle class="lg-dot" cx="12" cy="20" r="4.2" fill="#1a1a1a" />
        <path
          class="lg-arrow"
          d="M18 20h10m-4.6-4.8L28.2 20l-4.8 4.8"
          fill="none"
          stroke="#1a1a1a"
          stroke-width="3"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      <span class="name">Playmover</span>
    </div>

    <div class={["gsearch", { off: !hasSearch }]}>
      <Icon name="search" size={16} class="gsi" />
      <input
        bind:this={searchEl}
        class="gsin"
        type="search"
        bind:value={app.search}
        placeholder={t("sel.search")}
        aria-label={t("sel.search")}
        disabled={!hasSearch}
        tabindex={hasSearch ? 0 : -1}
      />
      <span class="kbd gk" aria-hidden="true">Ctrl+F</span>
    </div>

    <div class="tools">
      <button
        class={["tb", { on: app.view === "report" }]}
        aria-current={app.view === "report" ? "page" : undefined}
        title={app.listening ? t("nav.report.ready") : t("nav.report.hint")}
        aria-label={t("nav.report")}
        onclick={() => showView(app.view === "report" ? "wizard" : "report")}
      >
        <Icon name="chart" size={17} />
      </button>
      <span class="tsep" aria-hidden="true"></span>
      <div class="settings" bind:this={settingsEl}>
        <button
          class={["tb", { on: settingsOpen }]}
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
            <div class="msep" role="presentation"></div>
            <div class="mnote">{t("shell.notAffiliated")}</div>
          </div>
        {/if}
      </div>
    </div>
  </header>

  <!-- Tab row (Argus): the steps as tabs with a sliding underline. -->
  <nav class="tabs" aria-label={t("nav.steps")} bind:this={navEl}>
    <ol class="steps">
      {#each STEPS as s, i (s.id)}
        {const done = $derived(isDone(i))}
        {const enabled = $derived(app.canEnter(i) && i <= app.reached + 1)}
        <li>
          <button
            class={["step", { active: app.view === "wizard" && app.step === i, done }]}
            disabled={!enabled}
            aria-current={app.view === "wizard" && app.step === i ? "step" : undefined}
            title={t(s.hint)}
            onclick={() => goto(i)}
          >
            {#if done}<span class="tick"><Icon name="check" size={12} stroke={2.6} /></span>{/if}
            <span class="l">{t(s.label)}</span>
          </button>
        </li>
      {/each}
      <li>
        <button
          class={["step", { active: app.view === "report" }]}
          aria-current={app.view === "report" ? "page" : undefined}
          title={app.listening ? t("nav.report.ready") : t("nav.report.hint")}
          onclick={() => showView("report")}
        >
          <span class="l">{t("nav.report")}</span>
        </button>
      </li>
    </ol>
    <div
      class={["ind", { on: ind.on, ready: indReady }]}
      style:width="{ind.w}px"
      style:transform="translateX({ind.x}px)"
      aria-hidden="true"
    ></div>
  </nav>

  <div class={["content", { wide }]} bind:this={main}>
    <div class="col">
      <UpdateBanner {busy} />
      {#if !wide}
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
      {/if}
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

  <!-- Status bar (Argus): chips on the left, the way on on the right. -->
  <footer class="status">
    <button class="chip" onclick={() => whatsNew.show()} aria-label={t("wn.open")} title={t("wn.open")}>
      v{whatsNew.version}
    </button>
    <span class="chip" title={app.library ? spotifyLine : t("side.noSource")}>
      <span class={["led", { on: !!app.library }]}></span>
      Spotify
      {#if app.library}<span class="cm">{spotifyLine}</span>{/if}
    </span>
    <span class="chip" title={app.ytm ? (app.ytm.name ?? app.ytm.handle ?? t("side.connected")) : t("side.notConnected")}>
      <span class={["led", { on: !!app.ytm }]}></span>
      YouTube Music
      {#if app.ytm}<span class="cm">{app.ytm.name ?? app.ytm.handle ?? t("side.connected")}</span>{/if}
    </span>
    {#if !api.isTauri}<span class="chip demo" title={t("side.demoHint")}>{t("side.demo")}</span>{/if}
    {#if busy}
      <span class="chip live" role="status" in:popIn out:popOut>
        <Eq active size={12} />
        {t(app.transferring ? "shell.transferring" : "shell.matching")}
      </span>
    {/if}

    <div class="spacer"></div>

    {#if app.view === "report"}
      <button class="btn sm" onclick={() => showView("wizard")}>
        <Icon name="arrowLeft" size={14} /> {t("rep.back")}
      </button>
    {:else}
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
      {/if}
      <button class={["btn", { gone: app.step === 0 }]} onclick={() => goto(app.step - 1)} disabled={app.step === 0}>
        <Icon name="arrowLeft" size={14} /> {t("common.back")}
      </button>
      {#if app.step < 4}
        <button class="btn primary" onclick={() => goto(app.step + 1)} disabled={!canNext}>
          {nextLabel}
          <Icon name="arrowRight" size={14} stroke={2.2} />
        </button>
      {:else if app.startTransfer && !app.report && !app.transferring}
        <button class="btn primary" onclick={() => app.startTransfer?.()} disabled={app.preparing || updater.status === "downloading"}>
          {#if app.preparing}<span class="spinner"></span>{/if}
          {t("xfer.start")}
          <Icon name="arrowRight" size={14} stroke={2.2} />
        </button>
      {:else if app.report && !app.transferring}
        {#if app.listening}
          <button class="btn sm" onclick={() => showView("report")}>
            <Icon name="chart" size={14} /> {t("nav.report")}
          </button>
        {/if}
        <button class="btn primary" onclick={() => { app.newTransfer(); main?.scrollTo({ top: 0 }); }}>
          {t("xfer.again")}
          <Icon name="arrowRight" size={14} stroke={2.2} />
        </button>
      {/if}
    {/if}
  </footer>
</div>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKey} onresize={placeIndicator} />

{#if leave}
  <div class="scrim" transition:fade={{ duration: dur(T.fade) }}></div>
  <div class="ldlg" role="alertdialog" aria-modal="true" aria-labelledby="leave-t" aria-describedby="leave-b" in:popIn out:popOut>
    <span class="lic"><Icon name="alert" size={20} /></span>
    <h2 id="leave-t">{t(leaveKind === "transfer" ? "leave.transfer.title" : "leave.match.title")}</h2>
    <p id="leave-b">{t(leaveKind === "transfer" ? "leave.transfer.body" : "leave.match.body")}</p>
    <div class="lbtns">
      <button class="btn danger" onclick={confirmLeave} disabled={leaving}>
        {#if leaving}<span class="spinner"></span>{/if}
        {t(leaveKind === "transfer" ? "leave.transfer.stop" : "leave.match.stop")}
      </button>
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn primary" onclick={() => (leave = null)} disabled={leaving} autofocus>{t("leave.stay")}</button>
    </div>
  </div>
{/if}

<Toasts />
<WhatsNew />
<UpdateScreen {busy} />

<style>
  .shell {
    display: grid;
    grid-template-rows: 52px 40px minmax(0, 1fr) 48px;
    height: 100vh;
    /* The window colour comes from body; the music field (MusicField,
       z-index 0) shows between the panes. */
    position: relative;
    z-index: 1;
    background: transparent;
  }

  /* --- title row --- */
  .title {
    display: grid;
    grid-template-columns: 1fr minmax(240px, 480px) 1fr;
    align-items: center;
    gap: var(--s4);
    padding: 0 var(--s3) 0 var(--s4);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .logo {
    width: 22px;
    height: 22px;
    flex: none;
  }
  /* The mark breathes while a job runs: the dot (Spotify side) pulses and the
     arrow nudges towards YouTube. Hovering the brand plays it once. */
  .logo :is(.lg-dot, .lg-arrow) {
    transform-box: fill-box;
    transform-origin: center;
  }
  .logo.busy .lg-dot {
    animation: lg-pulse 1.4s var(--ease-soft) infinite;
  }
  .logo.busy .lg-arrow {
    animation: lg-nudge 1.4s var(--ease-soft) infinite;
  }
  .brand:hover .logo:not(.busy) .lg-dot {
    animation: lg-pulse 700ms var(--ease-soft);
  }
  .brand:hover .logo:not(.busy) .lg-arrow {
    animation: lg-nudge 700ms var(--ease-soft);
  }
  @keyframes lg-pulse {
    0%,
    100% {
      transform: scale(1);
    }
    40% {
      transform: scale(0.72);
    }
  }
  @keyframes lg-nudge {
    0%,
    30%,
    100% {
      transform: translateX(0);
    }
    65% {
      transform: translateX(2.4px);
    }
  }
  .name {
    font-size: var(--fs-md);
  }

  .gsearch {
    position: relative;
    display: flex;
    align-items: center;
    height: 34px;
    border-radius: var(--r);
    border: 1px solid var(--line);
    border-bottom-color: var(--line-2);
    background: var(--surface);
    transition:
      opacity var(--t) var(--ease),
      border-color var(--t-fast) var(--ease-soft);
  }
  .gsearch:hover:not(.off) {
    background: var(--surface-2);
  }
  .gsearch:focus-within {
    background: var(--surface);
    border-bottom-color: var(--accent);
    box-shadow: inset 0 -1px 0 var(--accent);
  }
  .gsearch.off {
    opacity: 0.45;
  }
  .gsearch :global(.gsi) {
    position: absolute;
    left: 11px;
    color: var(--muted);
    pointer-events: none;
  }
  .gsin {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 var(--s2) 0 36px;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    outline: none;
  }
  .gsin::placeholder {
    color: var(--muted);
  }
  .gsin::-webkit-search-cancel-button {
    cursor: pointer;
  }
  .gk {
    margin-right: 7px;
    border-bottom-width: 1px;
    color: var(--muted);
    background: transparent;
  }

  .tools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--s1);
  }
  .tsep {
    width: 1px;
    height: 20px;
    margin: 0 var(--s1);
    background: var(--line-2);
  }
  .tb {
    display: grid;
    place-items: center;
    width: 36px;
    height: 32px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--surface);
    color: var(--text-2);
    cursor: pointer;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .tb:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .tb:active:not(:disabled) {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .tb.on {
    color: var(--accent);
    background: var(--accent-soft);
    border-color: var(--accent-line);
  }
  .tb:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .settings {
    position: relative;
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 40;
    width: 252px;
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
    width: 7px;
    height: 7px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--faint);
    flex: none;
  }
  .acct .led {
    margin-top: 7px;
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
    border-radius: var(--r);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    cursor: pointer;
    text-align: left;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .mi:hover {
    background: var(--hover);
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
    border-radius: var(--r-xs);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .s3:hover {
    color: var(--text);
  }
  .s3.on {
    background: var(--surface);
    color: var(--text);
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

  /* --- tab row --- */
  .tabs {
    position: relative;
    display: flex;
    align-items: stretch;
    padding: 0 var(--s2);
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    gap: 2px;
  }
  .steps li {
    display: flex;
  }
  .step {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 var(--s3);
    border: 0;
    border-radius: var(--r);
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: var(--fs-md);
    white-space: nowrap;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft);
  }
  .step:hover:not(:disabled):not(.active) {
    color: var(--text);
    background: var(--hover);
  }
  .step:disabled {
    cursor: default;
    color: var(--faint);
    opacity: 0.7;
  }
  .step.active {
    color: var(--text);
    font-weight: 600;
  }
  .tick {
    display: grid;
    color: var(--ok);
  }
  .ind {
    position: absolute;
    left: 0;
    bottom: 3px;
    height: 3px;
    border-radius: 3px;
    background: var(--accent);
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

  /* --- content --- */
  .content {
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }
  .col {
    width: 100%;
    max-width: var(--col);
    margin: 0 auto;
    padding: var(--s6) var(--s6) var(--s10);
  }
  /* Wide pages (Argus): the full window, a small inset. */
  .content.wide {
    overflow: hidden;
  }
  .content.wide .col {
    max-width: none;
    height: 100%;
    padding: var(--s1) var(--s3) var(--s3);
  }
  .content.wide .page {
    height: 100%;
  }
  .head {
    margin-bottom: var(--s6);
  }
  h1 {
    font-size: var(--fs-xl);
    line-height: 28px;
  }
  .sub {
    margin-top: var(--s1);
    color: var(--muted);
  }

  /* --- leave dialog (Fluent ContentDialog) --- */
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--scrim);
  }
  .ldlg {
    position: fixed;
    z-index: 61;
    top: 50%;
    left: 50%;
    width: min(440px, calc(100vw - 32px));
    translate: -50% -50%;
    padding: var(--s6) var(--s6) var(--s4);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow-dialog);
  }
  .lic {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    margin-bottom: var(--s3);
    border-radius: var(--r);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .ldlg h2 {
    font-size: var(--fs-xl);
    line-height: 28px;
  }
  .ldlg p {
    margin-top: var(--s2);
    color: var(--text-2);
  }
  .lbtns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s2);
    margin-top: var(--s6);
  }

  /* --- status bar --- */
  .status {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 0 var(--s3);
    min-width: 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 10px;
    border: 1px solid var(--line);
    border-radius: 999px;
    background: var(--surface);
    color: var(--text-2);
    font: inherit;
    font-size: var(--fs-xs);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  button.chip {
    cursor: pointer;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  button.chip:hover {
    background: var(--surface-2);
  }
  .cm {
    color: var(--muted);
  }
  .chip.demo {
    color: var(--warn);
  }
  .chip.live {
    color: var(--accent);
    border-color: var(--accent-line);
    background: linear-gradient(var(--accent-soft), var(--accent-soft)) var(--surface);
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .hint.sum {
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 1100px) {
    .cm {
      display: none;
    }
  }
  @media (max-width: 860px) {
    .step:not(.active) .l {
      max-width: 9ch;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .gk {
      display: none;
    }
  }
</style>
