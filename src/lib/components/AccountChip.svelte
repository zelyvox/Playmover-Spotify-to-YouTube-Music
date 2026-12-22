<script lang="ts">
  // Status-bar chip for YouTube Music: which account is in use, and a small
  // menu to sign in, switch or sign out.
  import { app } from "$lib/state.svelte";
  import { account } from "$lib/account.svelte";
  import { popIn, popOut } from "$lib/motion.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let open = $state(false);
  let root: HTMLElement | undefined = $state();
  let chip: HTMLButtonElement | undefined = $state();

  const off = $derived(!!account.busy || account.locked);

  function onClick(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || !open) return;
    open = false;
    chip?.focus();
  }
</script>

<svelte:window onclick={onClick} onkeydown={onKey} />

<div class="acc" bind:this={root}>
  <button
    bind:this={chip}
    class={["chip", { on: open }]}
    onclick={() => (open = !open)}
    aria-expanded={open}
    aria-controls="ytm-menu"
    title="YouTube Music: {account.label}"
  >
    {#if account.busy}<span class="spinner"></span>{:else}<span class={["led", { on: !!app.ytm }]}></span>{/if}
    YouTube Music
    {#if app.ytm}<span class="cm">{account.label}</span>{/if}
    <span class={["chev", { up: open }]}><Icon name="chevronDown" size={12} stroke={2.2} /></span>
  </button>

  {#if open}
    <div class="menu" id="ytm-menu" role="group" aria-label={t("tgt.accountTitle")} in:popIn out:popOut>
      <div class="who">
        <span class={["av", { none: !app.ytm }]} aria-hidden="true">
          {#if app.ytm}{(app.ytm.name ?? app.ytm.handle ?? "?").replace(/^@/, "").slice(0, 1).toLocaleUpperCase()}{:else}<Icon name="user" size={16} />{/if}
        </span>
        <div class="tx">
          <span class="nm">{app.ytm ? (app.ytm.name ?? t("tgt.unnamed")) : t("side.notConnected")}</span>
          <span class="hd">{app.ytm?.handle ?? "YouTube Music"}</span>
        </div>
      </div>
      <div class="sep" role="presentation"></div>
      {#if account.busy === "login"}
        <p class="note" role="status">{t("tgt.waiting")}</p>
        <button class="mi" onclick={() => account.cancelLogin()}><Icon name="x" size={15} /> {t("common.cancel")}</button>
      {:else if app.ytm}
        <button class="mi" disabled={off} onclick={() => account.switchAccount()}><Icon name="refresh" size={15} /> {t("acct.switch")}</button>
        <button class="mi" disabled={off} onclick={() => account.logout()}><Icon name="logout" size={15} /> {t("acct.logout")}</button>
        <p class="note">{t(account.locked ? "acct.locked" : "acct.switchNote")}</p>
      {:else}
        <button class="mi" disabled={off} onclick={() => account.login()}><Icon name="user" size={15} /> {t("acct.login")}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .acc {
    position: relative;
    flex: none;
  }
  /* Same chip as the rest of the status bar (+page.svelte). */
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 8px 0 10px;
    border: 1px solid var(--line);
    border-radius: 999px;
    background: var(--surface);
    color: var(--text-2);
    font: inherit;
    font-size: var(--fs-xs);
    white-space: nowrap;
    cursor: pointer;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .chip:hover,
  .chip.on {
    background: var(--surface-2);
  }
  .chip .spinner {
    width: 10px;
    height: 10px;
  }
  .led {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--faint);
  }
  .led.on {
    background: var(--ok);
    box-shadow: none;
  }
  .cm {
    max-width: 18ch;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
  }
  .chev {
    display: grid;
    color: var(--muted);
    transform: rotate(180deg);
    transition: transform var(--t) var(--ease);
  }
  .chev.up {
    transform: none;
  }
  .menu {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    z-index: 40;
    width: 260px;
    padding: var(--s1);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
    transform-origin: bottom left;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: var(--s2);
  }
  .av {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .av.none {
    background: var(--bg-2);
    color: var(--muted);
  }
  .tx {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .nm,
  .hd {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nm {
    font-size: var(--fs-md);
    font-weight: 600;
  }
  .hd {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .sep {
    height: 1px;
    margin: var(--s1);
    background: var(--line);
  }
  .mi {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 32px;
    padding: 0 var(--s2);
    border: 0;
    border-radius: var(--r);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    text-align: left;
    cursor: pointer;
  }
  .mi:hover:not(:disabled) {
    background: var(--hover);
  }
  .mi:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .note {
    margin: 0;
    padding: var(--s1) var(--s2) 6px;
    font-size: var(--fs-xs);
    line-height: 1.45;
    color: var(--muted);
  }
  @media (max-width: 1000px) {
    .cm {
      display: none;
    }
  }
</style>
