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
    <span class="muted">{t("sel.summaryTracks", { n: app.selectedTracks.length })}</span>
  </div>
</div>

<ul class="list">
  {#each filtered as r, i (r.id)}
    {const on = $derived(!!app.selected[r.id])}
    {const sync = $derived(app.sync[r.id])}
    <li
      class={["row", { on }]}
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
        <div class={["cover", { liked: r.liked, top: r.id === TOP100_ID, albums: !!r.albums }]}>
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
          <span class={["chev", { open: open[r.id] }]}><Icon name="chevronDown" size={16} /></span>
        </button>
      </div>

      {#if r.liked}
        <div class="likedopt" role="radiogroup" aria-label={t("sel.likedHow")}>
          <span class="muted lo-l">{t("sel.likedHow")}</span>
          <label class={["seg", { sel: app.likedMode === "like" }]}>
            <input type="radio" name="likedMode" value="like" bind:group={app.likedMode} disabled={!on} />
            <Icon name="heart" size={14} />
            {t("sel.likedAsLike")}
          </label>
          <label class={["seg", { sel: app.likedMode === "playlist" }]}>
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
    <li class="empty">
      <Icon name="search" size={22} />
      <p>{t("sel.noResults", { q: query })}</p>
    </li>
  {/each}
</ul>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-bottom: var(--s4);
    flex-wrap: wrap;
  }
  .all {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 0 var(--s3);
    height: 36px;
    border-radius: var(--r);
    border: 1px solid var(--line-2);
    background: var(--surface);
    cursor: pointer;
    font-weight: 500;
    white-space: nowrap;
  }
  .search {
    position: relative;
    flex: 1;
    min-width: 200px;
  }
  .search :global(.sicon) {
    position: absolute;
    left: var(--s3);
    top: 50%;
    transform: translateY(-50%);
    color: var(--faint);
    pointer-events: none;
  }
  .search .input {
    padding-left: 36px;
  }
  .summary {
    display: flex;
    gap: var(--s2);
    font-size: var(--fs-sm);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .list {
    /* Left edge of the playlist name (row padding + checkbox + cover and
       their gaps): the liked option and the preview line up under it. */
    --name-x: calc(var(--s4) + 16px + var(--s3) + 36px + var(--s3));
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .row {
    transition: background-color var(--t) var(--ease-soft);
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .row:not(.on) .cover,
  .row:not(.on) .meta {
    opacity: 0.55;
  }
  .main {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 10px var(--s3) 10px var(--s4);
  }
  .cover {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
    transition: opacity var(--t) var(--ease);
  }
  .cover.liked,
  .cover.albums,
  .cover.top {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    cursor: pointer;
    transition: opacity var(--t) var(--ease);
  }
  .nm {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: var(--fs-sm);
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
    width: 140px;
    height: 32px;
    font-size: var(--fs-sm);
  }
  .exp {
    width: 28px;
    padding: 0;
  }
  .chev {
    display: grid;
    transition: transform var(--t) var(--ease);
  }
  .chev.open {
    transform: rotate(180deg);
  }

  .likedopt {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex-wrap: wrap;
    padding: 0 var(--s4) var(--s3) var(--name-x);
  }
  .lo-l {
    font-size: var(--fs-sm);
    margin-right: var(--s1);
  }
  .seg {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: var(--r-sm);
    border: 1px solid var(--line-2);
    background: var(--surface);
    font-size: var(--fs-sm);
    color: var(--text-2);
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      border-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .seg:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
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
    color: var(--accent);
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }

  .preview {
    border-top: 1px solid var(--line);
    padding: var(--s2) var(--s4) var(--s3) var(--name-x);
    max-height: 300px;
    overflow-y: auto;
    background: var(--bg);
  }
  .preview ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .preview li {
    display: grid;
    grid-template-columns: 28px minmax(0, 1.2fr) minmax(0, 1fr) 48px;
    gap: var(--s3);
    padding: 6px 0;
    font-size: var(--fs-sm);
  }
  .preview li + li {
    border-top: 1px solid var(--line);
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
    font-size: var(--fs-sm);
    margin-top: var(--s2);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s2);
    padding: var(--s8);
    color: var(--muted);
  }

</style>
