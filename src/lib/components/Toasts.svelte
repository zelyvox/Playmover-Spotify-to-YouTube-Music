<script lang="ts">
  import { fly } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { dur, easeOut } from "$lib/motion.svelte";
  import { app } from "$lib/state.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "$lib/i18n/index.svelte";

  const icon = { error: "alert", success: "check", info: "info" } as const;
</script>

<div class="stack" aria-live="polite" aria-relevant="additions">
  {#each app.toasts as toast (toast.id)}
    <div
      class="toast {toast.tone}"
      role={toast.tone === "error" ? "alert" : "status"}
      in:fly={{ x: 28, duration: dur(280), easing: easeOut }}
      out:fly={{ x: 28, duration: dur(180) }}
      animate:flip={{ duration: dur(220), easing: easeOut }}
    >
      <span class="ic"><Icon name={icon[toast.tone]} size={16} stroke={2.2} /></span>
      <div class="body">
        <strong>{toast.title}</strong>
        {#if toast.message}<p>{toast.message}</p>{/if}
      </div>
      <button class="close" onclick={() => app.dismiss(toast.id)} aria-label={t("toast.close")}>
        <Icon name="x" size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .stack {
    position: fixed;
    right: 20px;
    bottom: 76px;
    z-index: 50;
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: min(360px, calc(100vw - 40px));
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 12px;
    align-items: start;
    padding: var(--s3);
    border-radius: var(--r-lg);
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: var(--shadow-pop);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
  }
  .error .ic {
    color: var(--bad);
    background: var(--bad-soft);
  }
  .success .ic {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .info .ic {
    color: var(--info);
    background: var(--info-soft);
  }
  .body {
    min-width: 0;
    padding-top: 2px;
  }
  strong {
    display: block;
    font-weight: 600;
    font-size: var(--fs-md);
  }
  p {
    margin-top: 2px;
    font-size: var(--fs-sm);
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .close {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .close:hover {
    background: var(--hover);
    color: var(--text);
  }
</style>
