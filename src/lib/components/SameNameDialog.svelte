<script lang="ts">
  // Asked before a transfer when the account already has playlists with the
  // names about to be created (or when that could not be checked): without it
  // a reinstall or a new computer doubles every list.
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { dur, popIn, popOut, T } from "$lib/motion.svelte";
  import { sentKeys, type SameName } from "$lib/state.svelte";
  import { t, num, type Key } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let {
    rows,
    error,
    ongo,
    oncancel,
  }: {
    rows: SameName[];
    /** Why the check failed; empty when it worked. */
    error: string;
    ongo: (rows: SameName[]) => void;
    oncancel: () => void;
  } = $props();

  const CHOICES: { v: SameName["choice"]; k: Key }[] = [
    { v: "add", k: "same.add" },
    { v: "new", k: "same.new" },
    { v: "skip", k: "same.skip" },
  ];

  let list = $state(untrack(() => rows.map((r) => ({ ...r }))));
  /** The choice every row shares, or null when they differ. */
  const common = $derived(list.every((r) => r.choice === list[0]?.choice) ? list[0]?.choice : null);

  let dlg: HTMLElement | undefined = $state();
  let main: HTMLButtonElement | undefined = $state();
  onMount(() => main?.focus());

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      oncancel();
    } else if (e.key === "Tab" && dlg) {
      // Keep the focus inside while the question is open.
      const f = [...dlg.querySelectorAll<HTMLElement>("button, select")];
      const at = f.indexOf(document.activeElement as HTMLElement);
      const to = e.shiftKey ? (at <= 0 ? f.length - 1 : at - 1) : at === f.length - 1 ? 0 : at + 1;
      e.preventDefault();
      f[to]?.focus();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="scrim" transition:fade={{ duration: dur(T.fade) }}></div>
<div class="dlg" bind:this={dlg} role="alertdialog" aria-modal="true" aria-labelledby="same-t" aria-describedby="same-b" in:popIn out:popOut>
  <header>
    <span class="ic"><Icon name="alert" size={20} /></span>
    <div>
      <h2 id="same-t">{t(error ? "same.failTitle" : "same.title")}</h2>
      <p id="same-b">{error ? t("same.failBody") : t("same.body", { n: list.length })}</p>
    </div>
  </header>

  {#if error}
    <p class="why">{error}</p>
  {:else}
    {#if list.length > 1}
      <div class="all">
        <span>{t("same.all")}</span>
        {#each CHOICES as c (c.v)}
          <button class={["btn sm", { on: common === c.v }]} aria-pressed={common === c.v} onclick={() => list.forEach((r) => (r.choice = c.v))}>
            {t(c.k)}
          </button>
        {/each}
      </div>
    {/if}
    <ul>
      {#each list as r (r.index)}
        <li>
          <span class="nm">
            <span class="n1" title={r.item.name}>{r.item.name}</span>
            <span class="n2">{t("same.counts", { a: sentKeys(r.item).length, b: r.existing.tracks === null ? "?" : num(r.existing.tracks) })}</span>
          </span>
          <select class="select" bind:value={r.choice} aria-label={r.item.name}>
            {#each CHOICES as c (c.v)}<option value={c.v}>{t(c.k)}</option>{/each}
          </select>
        </li>
      {/each}
    </ul>
    <p class="hint">{t("same.addHint")}</p>
  {/if}

  <div class="btns">
    <button class="btn" onclick={oncancel}>{t("common.cancel")}</button>
    <button class="btn primary" bind:this={main} onclick={() => ongo($state.snapshot(list) as SameName[])}>{t(error ? "same.goAnyway" : "same.go")}</button>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--scrim);
  }
  .dlg {
    position: fixed;
    z-index: 61;
    inset: 0;
    margin: auto;
    width: min(560px, calc(100vw - 48px));
    height: fit-content;
    max-height: calc(100vh - 96px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 22px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow-dialog);
  }
  header {
    display: flex;
    gap: 12px;
  }
  .ic {
    flex: none;
    color: var(--warn);
  }
  h2 {
    margin: 0 0 4px;
    font-size: 16px;
  }
  p {
    margin: 0;
  }
  header p,
  .hint,
  .why,
  .n2,
  .all span {
    color: var(--muted);
    font-size: 13px;
  }
  .why {
    overflow-wrap: anywhere;
  }
  .all {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .all .on {
    border-color: var(--accent);
    color: var(--accent);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    min-height: 0;
    border-block: 1px solid var(--line);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 2px;
  }
  li + li {
    border-top: 1px solid var(--line);
  }
  .nm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .n1 {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li .select {
    width: 170px;
    flex: none;
  }
  .btns {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
