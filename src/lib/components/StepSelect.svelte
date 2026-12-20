<script lang="ts">
  import { onMount } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { dur, stagger, easeOut } from "$lib/motion.svelte";
  import { app, ALBUMS_ID, LIKED_ID, TOP100_ID } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import type { Album, Privacy, Track } from "$lib/types";
  import Icon from "./Icon.svelte";

  interface Row {
    id: string;
    name: string;
    owner: string | null;
    tracks: Track[];
    liked: boolean;
    /** Set only on the saved-albums row. */
    albums: Album[] | null;
  }

  let query = $state("");
  let open = $state<Record<string, boolean>>({});

  const rows: Row[] = $derived.by(() => {
    const lib = app.library;
    if (!lib) return [];
    const out: Row[] = [];
    if (lib.liked.length) out.push({ id: LIKED_ID, name: t("liked.name"), owner: null, tracks: lib.liked, liked: true, albums: null });
    if (lib.albums?.length)
      out.push({ id: ALBUMS_ID, name: t("albums.name"), owner: null, tracks: [], liked: false, albums: lib.albums });
    for (const p of lib.playlists) out.push({ id: p.id, name: p.name, owner: p.owner, tracks: p.tracks, liked: false, albums: null });
    return out;
  });

  const filtered = $derived.by(() => {
    const q = query.trim().toLocaleLowerCase();
    if (!q) return rows;
    return rows.filter(
      (r) =>
        r.name.toLocaleLowerCase().includes(q) ||
        r.tracks.some((tr) => tr.title.toLocaleLowerCase().includes(q) || tr.artists.some((a) => a.toLocaleLowerCase().includes(q))) ||
        (r.albums ?? []).some((al) => al.title.toLocaleLowerCase().includes(q) || al.artists.some((a) => a.toLocaleLowerCase().includes(q))),
    );
  });

  const selCount = $derived(filtered.filter((r) => app.selected[r.id]).length);
  const allOn = $derived(filtered.length > 0 && selCount === filtered.length);
  const someOn = $derived(selCount > 0 && !allOn);

  function toggleAll() {
    const v = !allOn;
    for (const r of filtered) app.selected[r.id] = v;
  }

  onMount(async () => {
    const pls = (app.library?.playlists ?? []).filter((p) => p.id !== TOP100_ID);
    if (!pls.length) return;
    try {
      app.sync = await api.syncStatus(pls);
    } catch {
      /* smart sync is optional */
    }
  });

  const PRIVACY: { v: Privacy; k: "privacy.private" | "privacy.unlisted" | "privacy.public" }[] = [
    { v: "PRIVATE", k: "privacy.private" },
    { v: "UNLISTED", k: "privacy.unlisted" },
    { v: "PUBLIC", k: "privacy.public" },
  ];

  function fmtDur(ms: number | null) {
    if (!ms) return "";
    const s = Math.round(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
</script>

<div class="toolbar">
  <label class="all">
    <input type="checkbox" class="check" checked={allOn} indeterminate={someOn} onchange={toggleAll} />
    <span>{t("sel.selectAll")}</span>
  </label>
  <div class="search">
    <Icon name="search" size={16} class="sicon" />
    <input class="input" type="search" bind:value={query} placeholder={t("sel.search")} aria-label={t("sel.search")} />
  </div>
  <div class="summary">
    <strong>{t("sel.summaryLists", { n: app.selectionCount })}</strong>
    <span class="muted">· {t("sel.summaryTracks", { n: app.selectedTracks.length })}</span>
  </div>
</div>

<ul class="list">
  {#each filtered as r, i (r.id)}
    {@const on = !!app.selected[r.id]}
    {@const sync = app.sync[r.id]}
    <li
      class="row card"
      class:on
      in:fly={{ y: 10, duration: dur(280), delay: stagger(i), easing: easeOut }}
      animate:flip={{ duration: dur(240), easing: easeOut }}
    >
      <div class="main">
        <input
          type="checkbox"
          class="check"
          id="sel-{r.id}"
          bind:checked={app.selected[r.id]}
          aria-label={t("sel.include", { name: r.name })}
        />
        <div class="cover" class:liked={r.liked} class:top={r.id === TOP100_ID} class:albums={!!r.albums}>
          <Icon name={r.liked ? "heart" : r.albums ? "disc" : r.id === TOP100_ID ? "chart" : "music"} size={18} />
        </div>
        <label class="meta" for="sel-{r.id}">
          <span class="nm">{r.name}</span>
          <span class="sub">
            {r.albums ? t("albums.count", { n: r.albums.length }) : t("common.songs", { n: r.tracks.length })}{#if r.owner}<span class="dot">·</span>{r.owner}{/if}
          </span>
        </label>
        <div class="badges">
          {#if sync?.previouslyTransferred}
            <span class="pill neutral" title={t("sel.prevHint")}>{t("sel.prev")}</span>
            {#if sync.newTracks > 0}
              <span class="pill ok">{t("sel.newTracks", { n: sync.newTracks })}</span>
            {/if}
          {/if}
        </div>
        {#if r.albums}
          <span class="pill neutral" title={t("albums.hint")}>{t("albums.toLibrary")}</span>
        {:else if !r.liked || app.likedMode === "playlist"}
          <select class="select privacy" bind:value={app.privacy[r.id]} disabled={!on} aria-label={t("sel.privacy")}>
            {#each PRIVACY as p (p.v)}
              <option value={p.v}>{t(p.k)}</option>
            {/each}
          </select>
        {/if}
        <button
          class="btn sm ghost exp"
          onclick={() => (open[r.id] = !open[r.id])}
          aria-expanded={!!open[r.id]}
          aria-label={t("sel.preview")}
          title={t("sel.preview")}
        >
          <span class="chev" class:open={open[r.id]}><Icon name="chevronDown" size={16} /></span>
        </button>
      </div>

      {#if r.liked}
        <div class="likedopt" role="radiogroup" aria-label={t("sel.likedHow")}>
          <span class="muted lo-l">{t("sel.likedHow")}</span>
          <label class="seg" class:sel={app.likedMode === "like"}>
            <input type="radio" name="likedMode" value="like" bind:group={app.likedMode} disabled={!on} />
            <Icon name="heart" size={14} />
            {t("sel.likedAsLike")}
          </label>
          <label class="seg" class:sel={app.likedMode === "playlist"}>
            <input type="radio" name="likedMode" value="playlist" bind:group={app.likedMode} disabled={!on} />
            <Icon name="list" size={14} />
            {t("sel.likedAsPlaylist", { name: t("liked.playlistName") })}
          </label>
        </div>
      {/if}

      {#if open[r.id]}
        <div class="preview" transition:slide={{ duration: dur(220), easing: easeOut }}>
          <ol>
            {#each (r.albums ?? []).slice(0, 60) as al, i (i)}
              <li>
                <span class="n">{i + 1}</span>
                <span class="tt">{al.title}</span>
                <span class="ta">{al.artists.join(", ")}</span>
                <span class="td"></span>
              </li>
            {/each}
            {#each r.tracks.slice(0, 60) as tr, i (i)}
              <li>
                <span class="n">{i + 1}</span>
                <span class="tt">{tr.title}</span>
                <span class="ta">{tr.artists.join(", ")}</span>
                <span class="td">{fmtDur(tr.durationMs)}</span>
              </li>
            {/each}
          </ol>
          {#if Math.max(r.tracks.length, r.albums?.length ?? 0) > 60}
            <p class="more faint">{t("sel.more", { n: Math.max(r.tracks.length, r.albums?.length ?? 0) - 60 })}</p>
          {/if}
        </div>
      {/if}
    </li>
  {:else}
    <li class="empty card">
      <Icon name="search" size={22} />
      <p>{t("sel.noResults", { q: query })}</p>
    </li>
  {/each}
</ul>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }
  .all {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
    height: 40px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface);
    cursor: pointer;
    font-weight: 550;
    white-space: nowrap;
  }
  .search {
    position: relative;
    flex: 1;
    min-width: 200px;
  }
  .search :global(.sicon) {
    position: absolute;
    left: 12px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--faint);
    pointer-events: none;
  }
  .search .input {
    padding-left: 38px;
  }
  .summary {
    font-size: 13.5px;
    white-space: nowrap;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    border-radius: 14px;
    transition:
      border-color var(--t) var(--ease),
      box-shadow var(--t-slow) var(--ease),
      opacity var(--t) var(--ease);
  }
  .row:not(.on) {
    opacity: 0.62;
  }
  .row.on {
    border-color: rgba(159, 140, 255, 0.24);
    box-shadow:
      var(--shadow),
      0 10px 28px -20px rgba(159, 140, 255, 0.7);
  }
  .row:not(.on):hover {
    opacity: 0.85;
  }
  .main {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 12px 12px 16px;
  }
  .cover {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 10px;
    background: linear-gradient(135deg, #273041, #1b212b);
    color: var(--text-2);
    border: 1px solid var(--line);
  }
  .cover.liked {
    background: linear-gradient(135deg, rgba(62, 212, 155, 0.35), rgba(159, 140, 255, 0.35));
    color: #fff;
  }
  .cover.albums {
    background: linear-gradient(135deg, rgba(108, 184, 240, 0.4), rgba(159, 140, 255, 0.35));
    color: #fff;
  }
  .cover.top {
    background: linear-gradient(135deg, rgba(243, 182, 91, 0.4), rgba(242, 97, 122, 0.4));
    color: #fff;
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    cursor: pointer;
  }
  .nm {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 12.5px;
    color: var(--muted);
  }
  .dot {
    margin: 0 6px;
  }
  .badges {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .privacy {
    width: 148px;
    height: 34px;
    font-size: 13px;
  }
  .exp {
    width: 34px;
    padding: 0;
  }
  .chev {
    display: grid;
    transition: transform 0.2s var(--ease);
  }
  .chev.open {
    transform: rotate(180deg);
  }

  .likedopt {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 0 16px 14px 88px;
  }
  .lo-l {
    font-size: 12.5px;
    margin-right: 4px;
  }
  .seg {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 32px;
    padding: 0 12px;
    border-radius: 9px;
    border: 1px solid var(--line-2);
    font-size: 13px;
    color: var(--text-2);
    cursor: pointer;
    transition:
      background 0.15s,
      border-color 0.15s;
  }
  .seg input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .seg:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .seg.sel {
    color: var(--text);
    border-color: rgba(159, 140, 255, 0.5);
    background: rgba(159, 140, 255, 0.12);
  }

  .preview {
    border-top: 1px solid var(--line);
    padding: 8px 16px 12px 88px;
    max-height: 300px;
    overflow-y: auto;
  }
  .preview ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .preview li {
    display: grid;
    grid-template-columns: 28px minmax(0, 1.2fr) minmax(0, 1fr) 48px;
    gap: 12px;
    padding: 6px 0;
    font-size: 13px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.03);
  }
  .n,
  .td {
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }
  .td {
    text-align: right;
  }
  .tt,
  .ta {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ta {
    color: var(--muted);
  }
  .more {
    font-size: 12.5px;
    margin-top: 8px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 36px;
    color: var(--muted);
  }

  @media (max-width: 1060px) {
    .likedopt,
    .preview {
      padding-left: 16px;
    }
    .privacy {
      width: 128px;
    }
  }

  .seg {
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease),
      border-color var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      box-shadow var(--t) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .seg:active:not(:disabled) {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }

  .exp {
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease),
      border-color var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      box-shadow var(--t) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .exp:active:not(:disabled) {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
</style>
