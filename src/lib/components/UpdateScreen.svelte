<script lang="ts">
  // Update dialog, one surface for the whole life of an update: review the
  // offered version and its notes, then download, install and restart, or
  // recover from a failure. Layout follows Argus (header, version tiles,
  // facts, progress, notes, footer); values adapted to Nakil's tokens.
  import { fade, fly } from "svelte/transition";
  import { bezier, dur, popIn, popOut, T } from "$lib/motion.svelte";
  import { updater } from "$lib/updater.svelte";
  import { releaseUrl } from "$lib/changelog";
  import * as api from "$lib/api";
  import { t, num, i18n } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";

  /** A match or transfer is running: restarting now would cut it off. */
  let { busy = false }: { busy?: boolean } = $props();

  const failed = $derived(updater.status === "error");
  const working = $derived(updater.installing);
  const stage = $derived(updater.stage);
  const pct = $derived(updater.progress < 0 ? -1 : updater.progress);
  const mb = (b: number) => num(b / 1_000_000, 1);

  const title = $derived.by(() => {
    if (failed) return t("upd.screen.failed");
    if (!working) return t("upd.available", { v: updater.version });
    if (stage === "download") return t("upd.d.downloading", { v: updater.version });
    if (stage === "install") return t("upd.d.installing");
    return t("upd.d.restarting");
  });
  const date = $derived.by(() => {
    if (!updater.date) return "";
    const [y, m, d] = updater.date.split("-").map(Number);
    if (!y || !m || !d) return "";
    return new Date(y, m - 1, d).toLocaleDateString(i18n.tag, { day: "numeric", month: "long", year: "numeric" });
  });
  // Release notes arrive as markdown; show list items as plain lines.
  const lines = $derived(
    updater.notes
      .split("\n")
      .map((l) => l.replace(/^\s*(?:[-*+]|\d+\.)\s+/, "").replace(/[*_`#]/g, "").trim())
      .filter(Boolean)
      .slice(0, 12),
  );

  // Parts rise in one after another as the dialog opens (Argus: 16px,
  // 560 ms, 60 ms apart).
  const riseEase = bezier(0.2, 0.8, 0.2, 1);
  function rise(node: Element, { i = 0 } = {}) {
    return fly(node, { y: 16, duration: dur(560), delay: dur(Math.min(i, 8) * 60), easing: riseEase });
  }

  let primary: HTMLButtonElement | undefined = $state();
  $effect(() => {
    if (updater.screen) queueMicrotask(() => primary?.focus());
  });
  function onKey(e: KeyboardEvent) {
    if (updater.screen && e.key === "Escape" && !working) {
      e.preventDefault();
      updater.closeScreen();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if updater.screen}
  <div class="scrim" transition:fade={{ duration: dur(T.med) }} onclick={() => updater.closeScreen()} aria-hidden="true"></div>
  <div class="wrap">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="upd-title" in:popIn out:popOut>
      <div class="body">
        <header class="hd" in:rise={{ i: 0 }}>
          <div class={["mark", { bad: failed }]} aria-hidden="true">
            {#if failed}
              <Icon name="alert" size={20} stroke={2} />
            {:else}
              <svg viewBox="0 0 40 40" class="logo">
                <defs>
                  <linearGradient id="upd-lg" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0" stop-color="#3ed49b" />
                    <stop offset="0.45" stop-color="#4fb8e8" />
                    <stop offset="0.7" stop-color="#9f8cff" />
                    <stop offset="1" stop-color="#f2617a" />
                  </linearGradient>
                </defs>
                <rect width="40" height="40" rx="11" fill="url(#upd-lg)" />
                <circle cx="12" cy="20" r="4.2" fill="#1c1b18" />
                <path d="M18 20h10m-4.6-4.8L28.2 20l-4.8 4.8" fill="none" stroke="#1c1b18" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" />
              </svg>
            {/if}
          </div>
          <div class="ht">
            <h2 id="upd-title">{title}</h2>
            {#if date}<p class="date">{t("upd.d.released", { date })}</p>{/if}
          </div>
        </header>

        <div class="vers" in:rise={{ i: 1 }}>
          <div class="ver">
            <span class="vl">{t("upd.d.current")}</span>
            <span class="vv">v{updater.current || "?"}</span>
          </div>
          <span class="arrow" aria-hidden="true"><Icon name="arrowRight" size={16} /></span>
          <div class="ver next">
            <span class="vl">{t("upd.d.next")}</span>
            <span class="vv">v{updater.version}</span>
          </div>
        </div>

        <div class="facts" in:rise={{ i: 2 }}>
          {#if updater.total}
            <span class="fact">
              <Icon name="download" size={14} />
              {working && stage === "download"
                ? t("upd.bytes", { got: mb(updater.got), total: mb(updater.total) })
                : t("upd.d.size", { n: mb(updater.total) })}
            </span>
          {/if}
          {#if working && stage !== "download"}
            <span class="fact ok" in:fade={{ duration: dur(T.med) }}><Icon name="shield" size={14} /> {t("upd.d.verified")}</span>
          {/if}
          <span class="fact"><Icon name="globe" size={14} /> {t("upd.d.source")}</span>
        </div>

        {#if working}
          <div
            class={["bar", { indet: stage !== "download" || pct < 0 }]}
            role="progressbar"
            aria-label={title}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={stage === "download" && pct >= 0 ? Math.round(pct * 100) : undefined}
            in:fade={{ duration: dur(T.med) }}
          >
            <i style:transform={stage === "download" && pct >= 0 ? `scaleX(${pct})` : undefined}></i>
          </div>
        {/if}

        {#if failed}
          <p class="err" role="alert">{t("upd.screen.failedSub")}</p>
        {:else if lines.length}
          <section class="notes" in:rise={{ i: 3 }}>
            <h3>{t("upd.d.notes")}</h3>
            <ul>
              {#each lines as l, i (i)}
                <li>{l}</li>
              {/each}
            </ul>
          </section>
        {/if}

        {#if !failed}
          <p class="hint" in:rise={{ i: 4 }}>{busy && !working ? t("upd.busy") : t("upd.d.hint")}</p>
        {/if}
      </div>

      <footer class="ft">
        <button class="btn ghost" onclick={() => api.openExternal(releaseUrl(updater.version))}>
          GitHub <Icon name="external" size={14} />
        </button>
        <div class="spacer"></div>
        {#if working}
          <button class="btn primary" disabled bind:this={primary}>
            <span class="spinner"></span>
            {title}
          </button>
        {:else}
          <button class="btn" onclick={() => (failed ? updater.closeScreen() : (updater.later(), updater.closeScreen()))}>
            {failed ? t("common.close") : t("upd.later")}
          </button>
          <button class="btn primary" bind:this={primary} disabled={busy} onclick={() => void updater.install()}>
            {#if failed}<Icon name="refresh" size={15} />{/if}
            {failed ? t("upd.retry") : t("upd.d.install")}
          </button>
        {/if}
      </footer>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: var(--scrim);
  }
  .wrap {
    position: fixed;
    inset: 0;
    z-index: 81;
    display: grid;
    place-items: center;
    padding: var(--s8);
    pointer-events: none;
  }
  .dialog {
    pointer-events: auto;
    width: min(520px, 100%);
    max-height: calc(100vh - var(--s12) * 2);
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-xl);
    box-shadow: var(--shadow-dialog);
    overflow: hidden;
  }
  .body {
    min-height: 0;
    overflow-y: auto;
    padding: var(--s6) var(--s6) var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
  }

  .hd {
    display: flex;
    align-items: center;
    gap: var(--s4);
  }
  .mark {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
  }
  .logo {
    width: 40px;
    height: 40px;
  }
  .mark.bad {
    border-radius: 50%;
    background: var(--bad-soft);
    color: var(--bad);
  }
  .ht {
    min-width: 0;
  }
  h2 {
    font-size: 20px;
    line-height: 26px;
    letter-spacing: -0.015em;
  }
  .date {
    font-size: var(--fs-xs);
    color: var(--muted);
  }

  .vers {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: var(--s3);
  }
  .ver {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px var(--s3);
    border-radius: var(--r-sm);
    border: 1px solid var(--line);
    background: var(--bg);
  }
  .ver.next {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .vl {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .vv {
    font-size: var(--fs-lg);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .ver.next .vv {
    color: var(--accent);
  }
  .arrow {
    display: grid;
    color: var(--faint);
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s1) var(--s5);
    font-size: var(--fs-xs);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .fact {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .fact.ok {
    color: var(--ok);
  }

  .bar {
    height: 3px;
    border-radius: 2px;
    background: var(--accent-soft);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transform-origin: left center;
    transition: transform 0.25s var(--ease);
  }
  .bar.indet i {
    width: 40%;
    animation: sweep 1.4s var(--ease-move) infinite;
  }
  @keyframes sweep {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }

  .notes {
    padding-top: var(--s4);
    border-top: 1px solid var(--line);
  }
  h3 {
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  ul {
    margin: var(--s2) 0 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--text-2);
  }
  li::marker {
    color: var(--accent);
  }
  .hint {
    font-size: var(--fs-xs);
    color: var(--faint);
  }
  .err {
    font-size: var(--fs-sm);
    color: var(--bad);
  }

  .ft {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: var(--s3) var(--s6);
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
  .ft .btn:not(.ghost) {
    min-width: 96px;
  }
  .spacer {
    flex: 1;
  }
</style>
