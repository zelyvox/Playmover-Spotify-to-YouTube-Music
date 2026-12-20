<script lang="ts">
  import { fade } from "svelte/transition";
  import { dur } from "$lib/motion.svelte";
  import { updater } from "$lib/updater.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "$lib/i18n/index.svelte";

  /** A match or transfer is running: restarting now would cut it off. */
  let { busy = false }: { busy?: boolean } = $props();

  const show = $derived(
    !!updater.version &&
      !updater.dismissed &&
      (updater.status === "available" || updater.status === "downloading" || updater.status === "error"),
  );
  const pct = $derived(updater.progress < 0 ? -1 : Math.round(updater.progress * 100));
</script>

{#if show}
  <div class="upd" role="status" transition:fade={{ duration: dur(180) }}>
    <div class="top">
      <span class="ic"><Icon name="download" size={15} stroke={2.2} /></span>
      <div class="tx">
        {#if updater.status === "error"}
          <strong>{t("upd.failed")}</strong>
          <span>{t("upd.failed.sub")}</span>
        {:else if updater.status === "downloading"}
          <strong>{t("upd.downloading")}</strong>
          <span>{pct < 0 ? t("common.loading") : t("upd.pct", { p: pct })}</span>
        {:else}
          <strong>{t("upd.available", { v: updater.version })}</strong>
          <span>{busy ? t("upd.busy") : t("upd.ask")}</span>
        {/if}
      </div>
    </div>

    {#if updater.status === "downloading"}
      <div class="bar" class:indet={pct < 0}><i style:width={pct < 0 ? "40%" : `${pct}%`}></i></div>
    {:else}
      <div class="row">
        <button class="btn sm ghost" onclick={() => updater.later()}>{t("upd.later")}</button>
        <button class="btn sm primary" disabled={busy} onclick={() => void updater.install()}>
          {updater.status === "error" ? t("upd.retry") : t("upd.install")}
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .upd {
    margin: 0 0 var(--s3);
    padding: var(--s3);
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .top {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .ic {
    display: grid;
    place-items: center;
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--accent);
    background: var(--accent-soft);
  }
  .tx {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  strong {
    font-size: var(--fs-sm);
    font-weight: 600;
  }
  span {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 10px;
  }
  .bar {
    height: 4px;
    margin-top: 10px;
    border-radius: 4px;
    background: var(--line);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 0.2s;
  }
  .bar.indet i {
    animation: slide 1.2s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }
</style>
