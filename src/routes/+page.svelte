<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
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

  onMount(() => {
    api
      .ytmStatus()
      .then((a) => {
        app.ytm = a;
      })
      .catch(() => {});
    void updater.init();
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
        <circle cx="12" cy="20" r="4.2" fill="#0b0d12" />
        <path
          d="M18 20h10m-4.6-4.8L28.2 20l-4.8 4.8"
          fill="none"
          stroke="#0b0d12"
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

    <nav aria-label={t("nav.steps")}>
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
          <div class="cs">
            {#if app.library}
              {t("side.spotifyStat", { liked: likedCount, lists: plCount })}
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
            <div class="menu" role="group" aria-label={t("settings.title")} transition:fade={{ duration: 120 }}>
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
      {#if app.view === "report"}
        <div class="eyebrow">{t("rep.eyebrow")}</div>
        <h1>{t("rep.title")}</h1>
        <p class="sub">{t("rep.sub")}</p>
      {:else}
        <div class="eyebrow">{t("head.eyebrow", { n: app.step + 1, total: STEPS.length, label: t(STEPS[app.step].label) })}</div>
        <h1>{t(HEAD[app.step].title)}</h1>
        <p class="sub">{t(HEAD[app.step].sub)}</p>
      {/if}
    </header>

    <div class="content" bind:this={main}>
      {#key app.view + app.step}
        <div class="page" in:fade={{ duration: 180 }}>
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
          {#if nextHint}<span class="hint">{nextHint}</span>{/if}
          <button class="btn primary lg" onclick={() => goto(app.step + 1)} disabled={!canNext}>
            {nextLabel}
            <Icon name="arrowRight" size={16} stroke={2.2} />
          </button>
        {/if}
      </footer>
    {/if}
  </section>
</div>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKey} />

<Toasts />

<style>
  .shell {
    display: grid;
    grid-template-columns: 252px minmax(0, 1fr);
    height: 100vh;
  }

  /* --- sidebar --- */
  .side {
    display: flex;
    flex-direction: column;
    gap: 24px;
    padding: 22px 14px 16px;
    background: linear-gradient(180deg, rgba(255, 255, 255, 0.028), rgba(255, 255, 255, 0.008));
    border-right: 1px solid var(--line);
    min-height: 0;
    overflow-y: auto;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 8px;
  }
  .logo {
    width: 36px;
    height: 36px;
    flex: none;
    filter: drop-shadow(0 6px 16px rgba(159, 140, 255, 0.35));
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 18px;
    letter-spacing: -0.02em;
    line-height: 1.2;
  }
  .tag {
    font-size: 11.5px;
    color: var(--muted);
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
    gap: 12px;
    padding: 9px 10px;
    border: 0;
    border-radius: 12px;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background 0.15s;
  }
  .step:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.04);
  }
  .step:disabled {
    cursor: default;
    color: var(--faint);
  }
  .step.active {
    background: var(--grad-soft);
    color: var(--text);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.07);
  }
  .dot {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    border-radius: 50%;
    font-size: 12px;
    font-weight: 700;
    border: 1.5px solid rgba(255, 255, 255, 0.16);
    color: inherit;
    transition:
      background 0.2s var(--ease),
      border-color 0.2s var(--ease);
  }
  .step.active .dot {
    border-color: transparent;
    background: var(--grad);
    color: #0b0d12;
  }
  .step.done .dot {
    border-color: rgba(62, 212, 155, 0.4);
    color: var(--ok);
    background: rgba(62, 212, 155, 0.1);
  }
  .txt {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
    min-width: 0;
  }
  .l {
    font-weight: 600;
    font-size: 14px;
  }
  .h {
    font-size: 12px;
    color: var(--muted);
  }
  .step:disabled .h {
    color: var(--faint);
  }

  .status {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .conn {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 10px 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.02);
  }
  .cw {
    min-width: 0;
  }
  .led {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--faint);
    flex: none;
    transition: background 0.3s;
  }
  .conn.on .led {
    background: var(--ok);
    box-shadow: 0 0 0 4px rgba(62, 212, 155, 0.14);
  }
  .ct {
    font-size: 12.5px;
    font-weight: 600;
  }
  .cs {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sfoot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 2px 0 4px;
  }
  .demo {
    font-size: 11.5px;
    color: var(--warn);
    opacity: 0.8;
  }
  .settings {
    position: relative;
  }
  .icon {
    width: 32px;
    padding: 0;
  }
  .menu {
    position: absolute;
    bottom: calc(100% + 6px);
    right: 0;
    z-index: 40;
    min-width: 180px;
    padding: 6px;
    border-radius: 12px;
    background: var(--surface-2);
    border: 1px solid var(--line-2);
    box-shadow: 0 18px 40px -16px rgba(0, 0, 0, 0.8);
  }
  .mh {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    font-size: 11.5px;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .mi {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: 13.5px;
    cursor: pointer;
    text-align: left;
  }
  .mi:hover {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text);
  }
  .mi.on {
    color: var(--text);
  }
  .mi:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .msep {
    height: 1px;
    margin: 6px 4px;
    background: var(--line);
  }
  .mnote {
    padding: 2px 10px 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .sep {
    height: 1px;
    margin: 12px 10px;
    background: var(--line);
  }
  .step.extra .dot {
    border-style: dashed;
  }
  .step.extra.active .dot {
    border-style: solid;
  }

  /* --- main --- */
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .head {
    padding: 28px 40px 18px;
  }
  .eyebrow {
    font-size: 11.5px;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  h1 {
    margin-top: 6px;
    font-size: 26px;
    line-height: 1.2;
  }
  .sub {
    margin-top: 6px;
    color: var(--text-2);
    max-width: 680px;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 40px 32px;
    scrollbar-gutter: stable;
  }
  .page {
    max-width: 1080px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 40px;
    border-top: 1px solid var(--line);
    background: rgba(10, 12, 16, 0.7);
    backdrop-filter: blur(10px);
  }
  .spacer {
    flex: 1;
  }
  .hint {
    font-size: 13px;
    color: var(--muted);
  }

  @media (max-width: 1000px) {
    .shell {
      grid-template-columns: 224px minmax(0, 1fr);
    }
    .head,
    .content,
    .foot {
      padding-left: 28px;
      padding-right: 28px;
    }
  }
</style>
