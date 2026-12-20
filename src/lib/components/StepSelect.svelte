<script lang="ts">
  import { onMount } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { dur, stagger, easeOut } from "$lib/motion.svelte";
  import { app, ALBUMS_ID, LIKED_ID, TOP100_ID } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t, num, i18n } from "$lib/i18n/index.svelte";
  import type { Album, Playlist, Privacy, Track } from "$lib/types";
  import Icon from "./Icon.svelte";

  let query = $state("");
  /** Open song preview per playlist row. */
  let open = $state<Record<string, boolean>>({});
  /** Which library card's preview is open below the cards. */
  let libOpen = $state<string | null>(null);
  /** Covers that failed to load (offline, removed): show the initials instead. */
  let broken = $state<Record<string, boolean>>({});

  const lib = $derived(app.library);
  const liked = $derived(lib?.liked ?? []);
  const albums = $derived(lib?.albums ?? []);
  const playlists = $derived(lib?.playlists ?? []);

  const filtered: Playlist[] = $derived.by(() => {
    const q = query.trim().toLocaleLowerCase(i18n.tag);
    if (!q) return playlists;
    const has = (s: string) => s.toLocaleLowerCase(i18n.tag).includes(q);
    return playlists.filter((p) => has(p.name) || p.tracks.some((tr) => has(tr.title) || tr.artists.some(has)));
  });

  const pickedCount = $derived(playlists.filter((p) => app.selected[p.id]).length);
  const selCount = $derived(filtered.filter((p) => app.selected[p.id]).length);
  const allOn = $derived(filtered.length > 0 && selCount === filtered.length);
  const someOn = $derived(selCount > 0 && !allOn);

  function toggleAll() {
    const v = !allOn;
    for (const p of filtered) app.selected[p.id] = v;
  }

  onMount(async () => {
    const pls = playlists.filter((p) => p.id !== TOP100_ID);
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

  /** Privacy every list shares, or null when they differ. */
  const commonPrivacy = $derived.by((): Privacy | null => {
    const vals = new Set(playlists.map((p) => app.privacy[p.id] ?? "PRIVATE"));
    return vals.size === 1 ? [...vals][0] : null;
  });

  function setAllPrivacy(v: Privacy) {
    for (const p of playlists) app.privacy[p.id] = v;
  }

  /** Two letters for the cover placeholder: first letters of the first two words. */
  function initials(name: string) {
    const words = name.match(/\p{L}+/gu) ?? [];
    return words
      .slice(0, 2)
      .map((w) => w[0])
      .join("")
      .toLocaleUpperCase(i18n.tag);
  }

  function fmtDur(ms: number | null) {
    if (!ms) return "";
    const s = Math.round(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
</script>

{#snippet songs(tracks: Track[], albumList: Album[])}
  <ol>
    {#each albumList.slice(0, 60) as al, i (i)}
      <li>
        <span class="n">{i + 1}</span>
        <span class="tt">{al.title}</span>
        <span class="ta">{al.artists.join(", ")}</span>
        <span class="td"></span>
      </li>
    {/each}
    {#each tracks.slice(0, 60) as tr, i (i)}
      <li>
        <span class="n">{i + 1}</span>
        <span class="tt">{tr.title}</span>
        <span class="ta">{tr.artists.join(", ")}</span>
        <span class="td">{fmtDur(tr.durationMs)}</span>
      </li>
    {/each}
  </ol>
  {#if Math.max(tracks.length, albumList.length) > 60}
    <p class="more faint">{t("sel.more", { n: Math.max(tracks.length, albumList.length) - 60 })}</p>
  {/if}
{/snippet}

<!-- Liked songs and saved albums: the bulk of most libraries, shown first. -->
{#if liked.length || albums.length}
  <section class="sec">
    <h2 class="sh">{t("sel.library")}</h2>
    <div class="libgrid">
      {#if liked.length}
        {const on = $derived(!!app.selected[LIKED_ID])}
        <div class={["lcard", { on }]}>
          <label class="lhead">
            <span class="art lg"><Icon name="heart" size={20} /></span>
            <span class="lmeta">
              <span class="lname">{t("liked.name")}</span>
              <span class="lnum"><strong>{num(liked.length)}</strong> {t("sel.songsUnit", { n: liked.length })}</span>
            </span>
            <input type="checkbox" class="check" bind:checked={app.selected[LIKED_ID]} aria-label={t("sel.include", { name: t("liked.name") })} />
          </label>
          <div class="lbody" role="radiogroup" aria-label={t("sel.likedHow")}>
            <span class="lq">{t("sel.likedHow")}</span>
            <label class={["opt", { sel: app.likedMode === "like" }]}>
              <input type="radio" name="likedMode" value="like" bind:group={app.likedMode} disabled={!on} />
              <Icon name="heart" size={14} />
              <span class="ol">{t("sel.likedAsLike")}</span>
            </label>
            <label class={["opt", { sel: app.likedMode === "playlist" }]}>
              <input type="radio" name="likedMode" value="playlist" bind:group={app.likedMode} disabled={!on} />
              <Icon name="list" size={14} />
              <span class="ol">{t("sel.likedAsPlaylist", { name: t("liked.playlistName") })}</span>
            </label>
            {#if app.likedMode === "playlist"}
              <select class="select ghost lpriv" bind:value={app.privacy[LIKED_ID]} disabled={!on} aria-label={t("sel.privacy")}>
                {#each PRIVACY as p (p.v)}
                  <option value={p.v}>{t(p.k)}</option>
                {/each}
              </select>
            {/if}
          </div>
          <button class="btn sm ghost lmore" onclick={() => (libOpen = libOpen === LIKED_ID ? null : LIKED_ID)} aria-expanded={libOpen === LIKED_ID}>
            {t("sel.preview")}
            <span class={["chev", { open: libOpen === LIKED_ID }]}><Icon name="chevronDown" size={14} /></span>
          </button>
        </div>
      {/if}

      {#if albums.length}
        {const on = $derived(!!app.selected[ALBUMS_ID])}
        <div class={["lcard", { on }]}>
          <label class="lhead">
            <span class="art lg"><Icon name="disc" size={20} /></span>
            <span class="lmeta">
              <span class="lname">{t("albums.name")}</span>
              <span class="lnum"><strong>{num(albums.length)}</strong> {t("sel.albumsUnit", { n: albums.length })}</span>
            </span>
            <input type="checkbox" class="check" bind:checked={app.selected[ALBUMS_ID]} aria-label={t("sel.include", { name: t("albums.name") })} />
          </label>
          <div class="lbody">
            <span class="lq">{t("albums.toLibrary")}</span>
            <p class="lnote">{t("albums.hint")}</p>
          </div>
          <button class="btn sm ghost lmore" onclick={() => (libOpen = libOpen === ALBUMS_ID ? null : ALBUMS_ID)} aria-expanded={libOpen === ALBUMS_ID}>
            {t("sel.showAlbums")}
            <span class={["chev", { open: libOpen === ALBUMS_ID }]}><Icon name="chevronDown" size={14} /></span>
          </button>
        </div>
      {/if}
    </div>

    {#if libOpen}
      <div class="preview libprev" transition:slide={{ duration: dur(220), easing: easeOut }}>
        {@render songs(libOpen === LIKED_ID ? liked : [], libOpen === ALBUMS_ID ? albums : [])}
      </div>
    {/if}
  </section>
{/if}

{#if playlists.length}
  <section class="sec">
    <div class="shrow">
      <h2 class="sh">{t("sel.playlists")} <span class="shn">{num(playlists.length)}</span></h2>
      <div class="bulk" title={t("sel.privacyAllHint")}>
        <span class="bl">{t("sel.privacy")}</span>
        <div class="seg3" role="radiogroup" aria-label={t("sel.privacyAllHint")}>
          {#each PRIVACY as p (p.v)}
            <button class={["s3", { on: commonPrivacy === p.v }]} role="radio" aria-checked={commonPrivacy === p.v} onclick={() => setAllPrivacy(p.v)}>
              {t(p.k)}
            </button>
          {/each}
        </div>
      </div>
    </div>

    <div class="panel">
      <div class="phead">
        <input
          type="checkbox"
          class="check"
          checked={allOn}
          indeterminate={someOn}
          onchange={toggleAll}
          disabled={!filtered.length}
          aria-label={t("sel.selectAll")}
          title={t("sel.selectAll")}
        />
        <div class="search">
          <Icon name="search" size={16} class="sicon" />
          <input class="input" type="search" bind:value={query} placeholder={t("sel.search")} aria-label={t("sel.search")} />
        </div>
        <span class="picked">{t("sel.picked", { n: pickedCount, total: num(playlists.length) })}</span>
      </div>

      <ul class="list">
        {#each filtered as p, i (p.id)}
          {const on = $derived(!!app.selected[p.id])}
          {const sync = $derived(app.sync[p.id])}
          {const top = $derived(p.id === TOP100_ID)}
          <li
            class={["row", { on }]}
            in:fly={{ y: 10, duration: dur(280), delay: stagger(i), easing: easeOut }}
            animate:flip={{ duration: dur(240), easing: easeOut }}
          >
            <div class="main">
              <input type="checkbox" class="check" id="sel-{p.id}" bind:checked={app.selected[p.id]} aria-label={t("sel.include", { name: p.name })} />
              <span class="art" aria-hidden="true">
                {#if p.image && !broken[p.id]}<img
                    src={p.image}
                    alt=""
                    loading="lazy"
                    decoding="async"
                    referrerpolicy="no-referrer"
                    onerror={() => (broken[p.id] = true)}
                  />{:else if top}<Icon name="chart" size={18} />{:else}{initials(p.name)}{/if}
              </span>
              <label class="meta" for="sel-{p.id}">
                <span class="nm" title={p.name}>{p.name}</span>
                <span class="sub">
                  <span class="cnt">{t("common.songs", { n: p.tracks.length })}</span>
                  {#if p.owner}<span class="own">{p.owner}</span>{/if}
                  {#if sync?.previouslyTransferred}
                    <span class="sync" title={t("sel.prevHint")}>
                      <Icon name="refresh" size={12} stroke={2.2} />
                      {t("sel.prev")}
                    </span>
                    {#if sync.newTracks > 0}
                      <span class="new">{t("sel.newTracks", { n: sync.newTracks })}</span>
                    {/if}
                  {/if}
                </span>
              </label>
              <select class="select ghost privacy" bind:value={app.privacy[p.id]} disabled={!on} aria-label={t("sel.privacy")}>
                {#each PRIVACY as pv (pv.v)}
                  <option value={pv.v}>{t(pv.k)}</option>
                {/each}
              </select>
              <button
                class="btn sm ghost exp"
                onclick={() => (open[p.id] = !open[p.id])}
                aria-expanded={!!open[p.id]}
                aria-label={t("sel.preview")}
                title={t("sel.preview")}
              >
                <span class={["chev", { open: open[p.id] }]}><Icon name="chevronDown" size={16} /></span>
              </button>
            </div>

            {#if open[p.id]}
              <div class="preview" transition:slide={{ duration: dur(220), easing: easeOut }}>
                {@render songs(p.tracks, [])}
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
    </div>
  </section>
{/if}

<style>
  .sec + .sec {
    margin-top: var(--s8);
  }
  .sh {
    font-size: var(--fs-lg);
    line-height: 22px;
    font-weight: 600;
    letter-spacing: -0.01em;
    margin-bottom: var(--s3);
  }
  .shn {
    margin-left: var(--s1);
    color: var(--faint);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
  .shrow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s4);
    flex-wrap: wrap;
    margin-bottom: var(--s3);
  }
  .shrow .sh {
    margin-bottom: 0;
  }

  /* --- library cards --- */
  .libgrid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--s3);
  }
  .lcard {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    transition: border-color var(--t) var(--ease-soft);
  }
  .lcard.on {
    border-color: var(--accent-line);
  }
  .lhead {
    display: flex;
    align-items: flex-start;
    gap: var(--s4);
    padding: var(--s4) var(--s4) 0;
    cursor: pointer;
  }
  .lmeta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }
  .lname {
    font-weight: 600;
    color: var(--text-2);
  }
  .lnum {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .lnum strong {
    font-size: var(--fs-2xl);
    line-height: 36px;
    font-weight: 600;
    letter-spacing: -0.02em;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    margin-right: 2px;
  }
  .lcard:not(.on) .art,
  .lcard:not(.on) .lmeta,
  .lcard:not(.on) .lbody {
    opacity: 0.55;
  }
  .lbody {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--s2);
    margin: var(--s4) var(--s4) 0;
    padding-top: var(--s3);
    border-top: 1px solid var(--line);
    transition: opacity var(--t) var(--ease);
  }
  .lq {
    font-size: var(--fs-sm);
    font-weight: 500;
    color: var(--text-2);
  }
  .lnote {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .opt {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-height: 32px;
    padding: 6px 10px;
    border-radius: var(--r);
    border: 1px solid var(--line-2);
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
  .opt:hover {
    border-color: var(--line-3);
  }
  .opt:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .opt input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .opt:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .opt.sel {
    color: var(--accent);
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .ol {
    min-width: 0;
  }
  .lpriv {
    align-self: flex-start;
  }
  .lmore {
    align-self: flex-start;
    margin: var(--s2);
    color: var(--muted);
    gap: var(--s1);
  }

  /* --- playlists --- */
  .bulk {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }
  .bl {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .seg3 {
    display: grid;
    grid-auto-flow: column;
    gap: 2px;
    padding: 2px;
    border-radius: var(--r);
    background: var(--bg-2);
  }
  .s3 {
    height: 28px;
    padding: 0 var(--s3);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft);
  }
  .s3:hover {
    color: var(--text);
  }
  .s3.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 500;
    box-shadow: var(--shadow-xs);
  }
  .s3:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .panel {
    /* Left edge of the list name (row padding + checkbox + cover and their
       gaps): the preview lines up under it. */
    --name-x: calc(var(--s4) + 16px + var(--s4) + 40px + var(--s3));
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    /* clip, not hidden: hidden would make this the sticky header's scroller. */
    overflow: clip;
  }
  .phead {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: var(--s4);
    padding: var(--s3) var(--s4);
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }
  .search {
    position: relative;
    flex: 1;
    min-width: 0;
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
    background: var(--bg);
  }
  .picked {
    font-size: var(--fs-sm);
    color: var(--muted);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .row:not(.on) .art,
  .row:not(.on) .meta {
    opacity: 0.55;
  }
  .main {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s3) var(--s3) var(--s3) var(--s4);
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .main:hover {
    background: var(--hover);
  }
  .main > .check {
    margin-right: var(--s1);
  }
  .art {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
    font-size: var(--fs-sm);
    font-weight: 600;
    letter-spacing: 0.02em;
    overflow: hidden;
    transition: opacity var(--t) var(--ease);
  }
  .art img {
    width: 100%;
    height: 100%;
    border-radius: inherit;
    object-fit: cover;
  }
  .art.lg {
    width: 48px;
    height: 48px;
    border-radius: var(--r-lg);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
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
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
    font-size: var(--fs-sm);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
  }
  .cnt {
    font-variant-numeric: tabular-nums;
  }
  .own {
    color: var(--faint);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sync {
    display: inline-flex;
    align-items: center;
    gap: var(--s1);
    color: var(--info);
    font-weight: 500;
  }
  .new {
    color: var(--ok);
    font-weight: 500;
  }
  .privacy {
    width: 116px;
    flex: none;
  }
  .select.ghost {
    height: 32px;
    padding: 0 var(--s6) 0 var(--s2);
    background-position: right var(--s2) center;
    text-align-last: right;
    font-size: var(--fs-sm);
    border-color: transparent;
    background-color: transparent;
    color: var(--text-2);
  }
  .select.ghost:hover:not(:disabled) {
    border-color: var(--line-2);
    background-color: var(--surface);
  }
  .select.ghost:disabled {
    opacity: 0;
  }
  .lpriv.select.ghost {
    width: 140px;
    text-align-last: left;
    padding-left: var(--s3);
    border-color: var(--line-2);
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

  .preview {
    border-top: 1px solid var(--line);
    padding: var(--s2) var(--s4) var(--s3) var(--name-x);
    max-height: 300px;
    overflow-y: auto;
    background: var(--bg);
  }
  .preview.libprev {
    margin-top: var(--s3);
    padding-left: var(--s4);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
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
