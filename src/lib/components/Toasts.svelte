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
    bottom: 84px;
    z-index: 50;
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: min(380px, calc(100vw - 40px));
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 12px;
    align-items: start;
    padding: 12px 12px 12px 14px;
    border-radius: 14px;
    background: rgba(24, 29, 36, 0.98);
    backdrop-filter: blur(14px);
    border: 1px solid var(--line-2);
    box-shadow:
      0 1px 0 rgba(255, 255, 255, 0.05) inset,
      0 22px 44px -18px rgba(0, 0, 0, 0.85);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
  }
  .error .ic {
    color: var(--bad);
    background: rgba(242, 97, 122, 0.14);
  }
  .success .ic {
    color: var(--ok);
    background: rgba(62, 212, 155, 0.14);
  }
  .info .ic {
    color: var(--info);
    background: rgba(108, 184, 240, 0.14);
  }
  .body {
    min-width: 0;
    padding-top: 3px;
  }
  strong {
    display: block;
    font-weight: 600;
    font-size: 13.5px;
  }
  p {
    margin-top: 2px;
    font-size: 13px;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .close {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .close:hover {
    background: rgba(255, 255, 255, 0.06);
    color: var(--text);
  }
</style>
