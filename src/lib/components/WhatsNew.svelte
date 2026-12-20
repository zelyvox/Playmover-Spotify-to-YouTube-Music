<script lang="ts">
  // "What's new in X" dialog: release date, previous → current version,
  // counts of new things and fixes, the notes, and a link to the GitHub
  // release. Content comes from the bundled changelog (no network).
  import { fade, scale } from "svelte/transition";
  import { dur, easeOut } from "$lib/motion.svelte";
  import { whatsNew } from "$lib/whatsnew.svelte";
  import { releaseUrl } from "$lib/changelog";
  import * as api from "$lib/api";
  import { t, i18n } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let closeBtn: HTMLButtonElement | undefined = $state();
  let dialogEl: HTMLElement | undefined = $state();
  let returnFocus: Element | null = null;

  const rel = $derived(whatsNew.release);
  const notes = $derived(rel?.notes ?? []);
  const features = $derived(notes.filter((n) => n.kind === "feature"));
  const fixes = $derived(notes.filter((n) => n.kind === "fix"));
  const date = $derived.by(() => {
    if (!rel) return "";
    const [y, m, d] = rel.date.split("-").map(Number);
    return new Date(y, m - 1, d).toLocaleDateString(i18n.tag, { day: "numeric", month: "long", year: "numeric" });
  });

  $effect(() => {
    if (whatsNew.open) {
      returnFocus = document.activeElement;
      queueMicrotask(() => closeBtn?.focus());
    }
  });

  function close() {
    whatsNew.close();
    if (returnFocus instanceof HTMLElement) returnFocus.focus();
  }

  function onKey(e: KeyboardEvent) {
    if (!whatsNew.open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "Tab" && dialogEl) {
      // Keep focus inside the dialog.
      const f = dialogEl.querySelectorAll<HTMLElement>("button:not(:disabled)");
      if (!f.length) return;
      const first = f[0];
      const last = f[f.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if whatsNew.open && rel}
  <div class="scrim" transition:fade={{ duration: dur(160) }} onclick={close} aria-hidden="true"></div>
  <div class="wrap">
    <div
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="wn-title"
      bind:this={dialogEl}
      transition:scale={{ start: 0.97, duration: dur(200), easing: easeOut, opacity: 0 }}
    >
      <header class="hd">
        <h2 id="wn-title">{t("wn.title", { v: `v${rel.version}` })}</h2>
        <p class="date">{t("wn.released", { date })}</p>
      </header>

      <div class="vers">
        <div class="ver">
          <span class="vl">{t("wn.before")}</span>
          <span class={["vv", { none: !whatsNew.previous }]}>
            {whatsNew.previous ? `v${whatsNew.previous}` : t("wn.firstInstall")}
          </span>
        </div>
        <span class="arrow" aria-hidden="true"><Icon name="arrowRight" size={16} /></span>
        <div class="ver cur">
          <span class="vl">{t("wn.current")}</span>
          <span class="vv">v{whatsNew.version}</span>
        </div>
      </div>

      <div class="counts">
        <span class="count fix"><span class="n">{fixes.length}</span>{t("wn.fixes")}</span>
        <span class="count feat"><span class="n">{features.length}</span>{t("wn.features")}</span>
      </div>

      <div class="body">
        {#if features.length}
          <h3>{t("wn.features")}</h3>
          <ul>
            {#each features as n, i (i)}
              <li>{i18n.locale === "tr" ? n.tr : n.en}</li>
            {/each}
          </ul>
        {/if}
        {#if fixes.length}
          <h3>{t("wn.fixes")}</h3>
          <ul>
            {#each fixes as n, i (i)}
              <li>{i18n.locale === "tr" ? n.tr : n.en}</li>
            {/each}
          </ul>
        {/if}
      </div>

      <footer class="ft">
        <button class="btn" onclick={() => api.openExternal(releaseUrl(rel.version))}>
          {t("wn.github")}
          <Icon name="external" size={14} />
        </button>
        <button class="btn primary" bind:this={closeBtn} onclick={close}>{t("common.close")}</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--scrim);
  }
  .wrap {
    position: fixed;
    inset: 0;
    z-index: 61;
    display: grid;
    place-items: center;
    padding: var(--s6);
    pointer-events: none;
  }
  .dialog {
    pointer-events: auto;
    width: min(480px, 100%);
    max-height: calc(100vh - var(--s12));
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-xl);
    box-shadow: var(--shadow-dialog);
    overflow: hidden;
  }
  .hd {
    padding: var(--s5) var(--s6) 0;
  }
  h2 {
    font-size: var(--fs-lg);
    line-height: 22px;
  }
  .date {
    margin-top: 2px;
    font-size: var(--fs-sm);
    color: var(--muted);
  }

  .vers {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: var(--s3);
    margin: var(--s4) var(--s6) 0;
  }
  .ver {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px var(--s3);
    border-radius: var(--r);
    background: var(--bg);
    border: 1px solid var(--line);
    min-width: 0;
  }
  .ver.cur {
    background: var(--accent-soft);
    border-color: var(--accent-line);
  }
  .vl {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .vv {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .vv.none {
    font-weight: 500;
    color: var(--text-2);
  }
  .ver.cur .vv {
    color: var(--accent);
  }
  .arrow {
    color: var(--faint);
    display: grid;
  }

  .counts {
    display: flex;
    gap: var(--s2);
    margin: var(--s4) var(--s6) 0;
  }
  .count {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 var(--s2) 0 var(--s1);
    border-radius: 999px;
    font-size: var(--fs-xs);
    font-weight: 500;
  }
  .n {
    display: grid;
    place-items: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 999px;
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    color: var(--surface);
  }
  .count.fix {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .count.fix .n {
    background: var(--ok);
  }
  .count.feat {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .count.feat .n {
    background: var(--accent);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--s2) var(--s6) var(--s5);
  }
  h3 {
    margin-top: var(--s4);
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
    color: var(--faint);
  }

  .ft {
    display: flex;
    justify-content: flex-end;
    gap: var(--s2);
    padding: var(--s3) var(--s6);
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
</style>
