<script lang="ts">
  // A quiet offer at the top of the column when an update is ready. "View"
  // opens the update dialog (UpdateScreen), where notes, download and
  // install live.
  import { fade } from "svelte/transition";
  import { dur, T } from "$lib/motion.svelte";
  import { updater } from "$lib/updater.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "$lib/i18n/index.svelte";

  /** A match or transfer is running: restarting now would cut it off. */
  let { busy = false }: { busy?: boolean } = $props();

  const show = $derived(
    !!updater.version &&
      !updater.dismissed &&
      !updater.screen &&
      (updater.status === "available" || updater.status === "error"),
  );
</script>

{#if show}
  <div class="upd" role="status" transition:fade={{ duration: dur(T.med) }}>
    <div class="top">
      <span class={["ic", { bad: updater.status === "error" }]}>
        <Icon name={updater.status === "error" ? "alert" : "download"} size={15} stroke={2.2} />
      </span>
      <div class="tx">
        {#if updater.status === "error"}
          <strong>{t("upd.failed")}</strong>
          <span>{t("upd.failed.sub")}</span>
        {:else}
          <strong>{t("upd.available", { v: updater.version })}</strong>
          <span>{busy ? t("upd.busy") : t("upd.ask")}</span>
        {/if}
      </div>
      <div class="acts">
        <button class="btn sm ghost" onclick={() => updater.later()}>{t("upd.later")}</button>
        <button class="btn sm primary" onclick={() => updater.openScreen()}>
          {updater.status === "error" ? t("upd.retry") : t("upd.view")}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .upd {
    margin: 0 0 var(--s6);
    padding: var(--s3) var(--s3) var(--s3) var(--s4);
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--accent-line);
  }
  .top {
    display: flex;
    gap: var(--s3);
    align-items: center;
  }
  .ic {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: var(--accent);
    background: var(--accent-soft);
  }
  .ic.bad {
    color: var(--bad);
    background: var(--bad-soft);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  strong {
    font-size: var(--fs-md);
    font-weight: 600;
  }
  span {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .acts {
    display: flex;
    gap: var(--s1);
    flex: none;
  }
</style>
