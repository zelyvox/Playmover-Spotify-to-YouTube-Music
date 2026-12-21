<script lang="ts">
  // Selection step, Argus layout: summary tiles on top, a grouped table of
  // everything that can be moved, and a detail pane for the row in focus.
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { dur, stagger, easeOut } from "$lib/motion.svelte";
  import { app, ALBUMS_ID, LIKED_ID, TOP100_ID } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t, num, i18n } from "$lib/i18n/index.svelte";
  import type { Album, Playlist, Privacy, Track } from "$lib/types";
  import Icon from "./Icon.svelte";

  /** Covers that failed to load (offline, removed): show the initials instead. */
  let broken = $state<Record<string, boolean>>({});

  const lib = $derived(app.library);
  const liked = $derived(lib?.liked ?? []);
  const albums = $derived(lib?.albums ?? []);
  const playlists = $derived(lib?.playlists ?? []);

  const q = $derived(app.search.trim().toLocaleLowerCase(i18n.tag));
  const has = (s: string) => s.toLocaleLowerCase(i18n.tag).includes(q);
  const filtered: Playlist[] = $derived(
    q ? playlists.filter((p) => has(p.name) || p.tracks.some((tr) => has(tr.title) || tr.artists.some(has))) : playlists,
  );
  const showLiked = $derived(liked.length > 0 && (!q || has(t("liked.name")) || liked.some((tr) => has(tr.title) || tr.artists.some(has))));
  const showAlbums = $derived(albums.length > 0 && (!q || has(t("albums.name")) || albums.some((a) => has(a.title) || a.artists.some(has))));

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
  function fmtTotal(tracks: Track[]) {
    const min = Math.round(tracks.reduce((a, tr) => a + (tr.durationMs ?? 0), 0) / 60000);
    if (!min) return "—";
    const h = Math.floor(min / 60);
    return h ? t("time.hm", { h, m: min % 60 }) : t("time.m", { m: min });
  }

  function focus(id: string) {
    app.focus = app.focus === id ? null : id;
  }
  /** Clicks on the row's own controls do not move the focus. */
  function rowClick(e: MouseEvent, id: string) {
    if ((e.target as HTMLElement).closest("input, select, button, label")) return;
    focus(id);
  }

  // --- detail pane --------------------------------------------------------
  type Detail =
    | { kind: "liked"; tracks: Track[] }
    | { kind: "albums"; albums: Album[] }
    | { kind: "list"; p: Playlist };
  const detail: Detail | null = $derived.by(() => {
    const f = app.focus;
    if (f === LIKED_ID && liked.length) return { kind: "liked", tracks: liked };
    if (f === ALBUMS_ID && albums.length) return { kind: "albums", albums };
    const p = playlists.find((x) => x.id === f);
    return p ? { kind: "list", p } : null;
  });

  const uniqueSongs = $derived(app.selectedTracks.length);
  const listsOn = $derived(app.selectionCount);
</script>

{#snippet cover(p: Playlist, size: "sm" | "lg")}
  <span class={["art", size]} aria-hidden="true">
    {#if p.image && !broken[p.id]}<img
        src={p.image}
        alt=""
        loading="lazy"
        decoding="async"
        referrerpolicy="no-referrer"
        onerror={() => (broken[p.id] = true)}
      />{:else if p.id === TOP100_ID}<Icon name="chart" size={size === "lg" ? 22 : 14} />{:else}{initials(p.name)}{/if}
  </span>
{/snippet}

{#snippet privacySelect(id: string, disabled: boolean)}
  <select class="select cell" bind:value={app.privacy[id]} {disabled} aria-label={t("sel.privacy")}>
    {#each PRIVACY as pv (pv.v)}
      <option value={pv.v}>{t(pv.k)}</option>
    {/each}
  </select>
{/snippet}

{#snippet trackList(tracks: Track[])}
  <ol class="tl">
    {#each tracks.slice(0, 100) as tr, i (i)}
      <li>
        <span class="tn">{i + 1}</span>
        <span class="tw">
          <span class="tt">{tr.title}</span>
          <span class="ta">{tr.artists.join(", ")}</span>
        </span>
        <span class="td">{fmtDur(tr.durationMs)}</span>
      </li>
    {/each}
  </ol>
  {#if tracks.length > 100}<p class="more">{t("sel.more", { n: tracks.length - 100 })}</p>{/if}
{/snippet}

<div class="sel">
  <!-- Summary tiles (Argus metric cards) -->
  <div class="tiles">
    <button class={["tile", { cur: app.focus === LIKED_ID }]} onclick={() => focus(LIKED_ID)} disabled={!liked.length}>
      <span class="tl1"><span class="dot" style:background="var(--c1)"></span>{t("liked.name")}</span>
      <span class="big">{num(liked.length)}</span>
      <span class="tl3">
        {#if !liked.length}—{:else if !app.selected[LIKED_ID]}{t("sel.tile.off")}{:else if app.likedMode === "like"}{t("sel.tile.asLike")}{:else}{t("sel.tile.asList")}{/if}
      </span>
    </button>
    <div class="tile static">
      <span class="tl1"><span class="dot" style:background="var(--c2)"></span>{t("sel.playlists")}</span>
      <span class="big">{num(pickedCount)}<span class="of">/ {num(playlists.length)}</span></span>
      <span class="tl3">{t("sel.tile.picked")}</span>
    </div>
    <button class={["tile", { cur: app.focus === ALBUMS_ID }]} onclick={() => focus(ALBUMS_ID)} disabled={!albums.length}>
      <span class="tl1"><span class="dot" style:background="var(--c3)"></span>{t("albums.name")}</span>
      <span class="big">{num(albums.length)}</span>
      <span class="tl3">{albums.length ? (app.selected[ALBUMS_ID] ? t("albums.toLibrary") : t("sel.tile.off")) : "—"}</span>
    </button>
    <div class="tile static">
      <span class="tl1"><span class="dot" style:background="var(--c4)"></span>{t("sel.tile.total")}</span>
      <span class="big">{num(uniqueSongs)}</span>
      <span class="tl3">{t("sel.summaryLists", { n: listsOn })}</span>
    </div>
  </div>

  <div class="main">
    <!-- Table -->
    <section class="table">
      <div class="thead">
        <div class="ttl">
          <span class="tcount">{t("sel.items", { n: num(playlists.length + (liked.length ? 1 : 0) + (albums.length ? 1 : 0)) })}</span>
          {#if q}<span class="tq">{t("sel.filtered", { q: app.search.trim() })}</span>{/if}
        </div>
        <div class="bulk" title={t("sel.privacyAllHint")}>
          <span class="bl">{t("sel.privacyAll")}</span>
          <div class="seg" role="radiogroup" aria-label={t("sel.privacyAllHint")}>
            {#each PRIVACY as p (p.v)}
              <button class={["sg", { on: commonPrivacy === p.v }]} role="radio" aria-checked={commonPrivacy === p.v} onclick={() => setAllPrivacy(p.v)}>
                {t(p.k)}
              </button>
            {/each}
          </div>
        </div>
      </div>

      <div class="cols" role="presentation">
        <span class="c-chk">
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
        </span>
        <span class="c-name">{t("sel.col.name")}</span>
        <span class="c-num">{t("sel.col.songs")}</span>
        <span class="c-own">{t("sel.col.owner")}</span>
        <span class="c-st">{t("sel.col.status")}</span>
        <span class="c-pv">{t("sel.col.privacy")}</span>
      </div>

      <div class="tbody">
        {#if showLiked || showAlbums}
          <div class="group" style:--gc="var(--c1)">
            <span class="gdot"></span>
            <span class="gname">{t("sel.library")}</span>
            <span class="gbadge">{(showLiked ? 1 : 0) + (showAlbums ? 1 : 0)}</span>
            <span class="gline"></span>
          </div>
          {#if showLiked}
            {const on = $derived(!!app.selected[LIKED_ID])}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div class={["row", { on, cur: app.focus === LIKED_ID }]} onclick={(e) => rowClick(e, LIKED_ID)}>
              <span class="c-chk"><input type="checkbox" class="check" bind:checked={app.selected[LIKED_ID]} aria-label={t("sel.include", { name: t("liked.name") })} /></span>
              <span class="c-name">
                <span class="art sm lib"><Icon name="heart" size={14} /></span>
                <button class="nm" onclick={() => focus(LIKED_ID)}>{t("liked.name")}</button>
                <span class="nx">{app.likedMode === "like" ? t("sel.tile.asLike") : t("sel.tile.asList")}</span>
              </span>
              <span class="c-num">{num(liked.length)}</span>
              <span class="c-own">—</span>
              <span class="c-st"></span>
              <span class="c-pv">{#if app.likedMode === "playlist"}{@render privacySelect(LIKED_ID, !on)}{:else}<span class="na">—</span>{/if}</span>
            </div>
          {/if}
          {#if showAlbums}
            {const on = $derived(!!app.selected[ALBUMS_ID])}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div class={["row", { on, cur: app.focus === ALBUMS_ID }]} onclick={(e) => rowClick(e, ALBUMS_ID)}>
              <span class="c-chk"><input type="checkbox" class="check" bind:checked={app.selected[ALBUMS_ID]} aria-label={t("sel.include", { name: t("albums.name") })} /></span>
              <span class="c-name">
                <span class="art sm lib"><Icon name="disc" size={14} /></span>
                <button class="nm" onclick={() => focus(ALBUMS_ID)}>{t("albums.name")}</button>
                <span class="nx">{t("albums.toLibrary")}</span>
              </span>
              <span class="c-num">{num(albums.length)}</span>
              <span class="c-own">—</span>
              <span class="c-st"></span>
              <span class="c-pv"><span class="na">—</span></span>
            </div>
          {/if}
        {/if}

        {#if playlists.length}
          <div class="group" style:--gc="var(--c2)">
            <span class="gdot"></span>
            <span class="gname">{t("sel.playlists")}</span>
            <span class="gbadge">{num(filtered.length)}</span>
            <span class="gline"></span>
          </div>
          {#each filtered as p, i (p.id)}
            {const on = $derived(!!app.selected[p.id])}
            {const sync = $derived(app.sync[p.id])}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div
              class={["row", { on, cur: app.focus === p.id }]}
              onclick={(e) => rowClick(e, p.id)}
              in:fly={{ y: 6, duration: dur(220), delay: stagger(Math.min(i, 16)), easing: easeOut }}
            >
              <span class="c-chk"><input type="checkbox" class="check" bind:checked={app.selected[p.id]} aria-label={t("sel.include", { name: p.name })} /></span>
              <span class="c-name">
                {@render cover(p, "sm")}
                <button class="nm" title={p.name} onclick={() => focus(p.id)}>{p.name}</button>
              </span>
              <span class="c-num">{num(p.tracks.length)}</span>
              <span class="c-own">{p.owner ?? "—"}</span>
              <span class="c-st">
                {#if sync?.previouslyTransferred}
                  {#if sync.newTracks > 0}
                    <span class="pill ok" title={t("sel.prevHint")}>{t("sel.newTracks", { n: sync.newTracks })}</span>
                  {:else}
                    <span class="pill info" title={t("sel.prevHint")}>{t("sel.prev")}</span>
                  {/if}
                {/if}
              </span>
              <span class="c-pv">{@render privacySelect(p.id, !on)}</span>
            </div>
          {:else}
            <div class="empty">
              <Icon name="search" size={20} />
              <p>{t("sel.noResults", { q: app.search.trim() })}</p>
            </div>
          {/each}
        {/if}
      </div>
    </section>

    <!-- Detail pane -->
    <aside class="detail" aria-live="polite">
      {#key app.focus}
        <div class="dwrap" in:fade={{ duration: dur(120) }}>
          {#if !detail}
            <div class="tips">
              <div class="tiph"><Icon name="info" size={15} /> {t("sel.tips")}</div>
              <p><Icon name="arrowRight" size={13} /> {t("sel.tip1")}</p>
              <p><span class="kbd">Ctrl+F</span> {t("sel.tip2")}</p>
              <p><Icon name="refresh" size={13} /> {t("sel.tip3")}</p>
            </div>
            <div class="dsum">
              <div class="drow"><span>{t("liked.name")}</span><span>{num(liked.length)}</span></div>
              <div class="drow"><span>{t("sel.playlists")}</span><span>{num(playlists.length)}</span></div>
              <div class="drow"><span>{t("albums.name")}</span><span>{num(albums.length)}</span></div>
              <div class="drow"><span>{t("sel.tile.total")}</span><span>{num(uniqueSongs)}</span></div>
            </div>
          {:else}
            {const tracks = $derived(detail.kind === "list" ? detail.p.tracks : detail.kind === "liked" ? detail.tracks : [])}
            <header class="dh">
              {#if detail.kind === "list"}
                {@render cover(detail.p, "lg")}
              {:else}
                <span class="art lg lib"><Icon name={detail.kind === "liked" ? "heart" : "disc"} size={22} /></span>
              {/if}
              <div class="dt">
                <h2>{detail.kind === "list" ? detail.p.name : detail.kind === "liked" ? t("liked.name") : t("albums.name")}</h2>
                <p>
                  {#if detail.kind === "list"}{detail.p.owner ?? ""}{:else if detail.kind === "liked"}Spotify{:else}{t("albums.toLibrary")}{/if}
                </p>
              </div>
              <button class="tb" onclick={() => (app.focus = null)} aria-label={t("common.close")} title={t("common.close")}>
                <Icon name="x" size={15} />
              </button>
            </header>

            <div class="mini">
              <div class="mt">
                <span class="ml">{detail.kind === "albums" ? t("albums.name") : t("sel.col.songs")}</span>
                <span class="mv">{num(detail.kind === "albums" ? detail.albums.length : tracks.length)}</span>
              </div>
              <div class="mt">
                <span class="ml">{t("sel.duration")}</span>
                <span class="mv">{detail.kind === "albums" ? "—" : fmtTotal(tracks)}</span>
              </div>
            </div>

            <dl class="props">
              {#if detail.kind === "list"}
                {const sync = $derived(app.sync[detail.p.id])}
                <dt>{t("sel.col.status")}</dt>
                <dd>{sync?.previouslyTransferred ? (sync.newTracks > 0 ? t("sel.newTracks", { n: sync.newTracks }) : t("sel.prev")) : t("sel.notYet")}</dd>
                <dt>{t("sel.col.privacy")}</dt>
                <dd>{@render privacySelect(detail.p.id, !app.selected[detail.p.id])}</dd>
              {:else if detail.kind === "liked"}
                <dt>{t("sel.likedHowShort")}</dt>
                <dd>
                  <div class="seg col" role="radiogroup" aria-label={t("sel.likedHow")}>
                    <button class={["sg", { on: app.likedMode === "like" }]} role="radio" aria-checked={app.likedMode === "like"} onclick={() => (app.likedMode = "like")}>
                      <Icon name="heart" size={13} /> {t("sel.likedAsLike")}
                    </button>
                    <button class={["sg", { on: app.likedMode === "playlist" }]} role="radio" aria-checked={app.likedMode === "playlist"} onclick={() => (app.likedMode = "playlist")}>
                      <Icon name="list" size={13} /> {t("sel.likedAsPlaylist", { name: t("liked.playlistName") })}
                    </button>
                  </div>
                </dd>
                {#if app.likedMode === "playlist"}
                  <dt>{t("sel.col.privacy")}</dt>
                  <dd>{@render privacySelect(LIKED_ID, !app.selected[LIKED_ID])}</dd>
                {/if}
              {:else}
                <dt>{t("sel.col.status")}</dt>
                <dd class="dn">{t("albums.hint")}</dd>
              {/if}
            </dl>

            <div class="dlist">
              {#if detail.kind === "albums"}
                <ol class="tl">
                  {#each detail.albums.slice(0, 100) as al, i (i)}
                    <li>
                      <span class="tn">{i + 1}</span>
                      <span class="tw"><span class="tt">{al.title}</span><span class="ta">{al.artists.join(", ")}</span></span>
                      <span class="td"></span>
                    </li>
                  {/each}
                </ol>
              {:else}
                {@render trackList(tracks)}
              {/if}
            </div>
          {/if}
        </div>
      {/key}
    </aside>
  </div>
</div>

<style>
  .sel {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: var(--s3);
    height: 100%;
  }

  /* --- tiles --- */
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface-glass);
    backdrop-filter: var(--glass-blur);
    overflow: hidden;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--s3) var(--s4) var(--s3);
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .tile + .tile {
    border-left: 1px solid var(--line);
  }
  button.tile {
    cursor: pointer;
  }
  button.tile:hover:not(:disabled) {
    background: var(--hover);
  }
  button.tile:disabled {
    cursor: default;
  }
  .tile.cur {
    background: var(--row-sel);
  }
  .tl1 {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
  }
  .big {
    margin-top: 2px;
    font-family: var(--font-display);
    font-size: var(--fs-2xl);
    line-height: 36px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .of {
    margin-left: 6px;
    font-family: var(--font);
    font-size: var(--fs-md);
    color: var(--muted);
  }
  .tl3 {
    font-size: var(--fs-xs);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* --- main: table + detail --- */
  .main {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: var(--s3);
    min-height: 0;
  }
  .table,
  .detail {
    min-height: 0;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface-glass);
    backdrop-filter: var(--glass-blur);
  }
  .table {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    overflow: hidden;
    /* Column template shared by the header and every row. */
    --cols: 40px minmax(0, 1fr) 76px minmax(0, 150px) 150px 132px;
  }
  .thead {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s4);
    padding: var(--s3) var(--s3) var(--s2) var(--s4);
  }
  .ttl {
    display: flex;
    align-items: baseline;
    gap: var(--s2);
    min-width: 0;
  }
  .tcount {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-variant-numeric: tabular-nums;
  }
  .tq {
    font-size: var(--fs-sm);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bulk {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex: none;
  }
  .bl {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .seg {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--bg-2);
  }
  .seg.col {
    display: grid;
    width: 100%;
  }
  .sg {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--r-xs);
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
  .seg.col .sg {
    height: 30px;
    white-space: normal;
    text-align: left;
  }
  .sg:hover {
    color: var(--text);
  }
  .sg.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--line), var(--shadow-xs);
  }
  .sg.on :global(svg) {
    color: var(--accent);
  }

  .cols,
  .row {
    display: grid;
    grid-template-columns: var(--cols);
    align-items: center;
    column-gap: var(--s3);
    padding: 0 var(--s3) 0 var(--s2);
  }
  .cols {
    height: 34px;
    border-bottom: 1px solid var(--line);
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .c-chk {
    display: grid;
    place-items: center;
  }
  .c-num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .c-own {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  .cols .c-own {
    color: inherit;
  }
  .c-name {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .tbody {
    overflow-y: auto;
    min-height: 0;
    padding-bottom: var(--s2);
  }
  .group {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 36px;
    padding: 0 var(--s3) 0 var(--s4);
    background: color-mix(in srgb, var(--gc) 7%, transparent);
    position: sticky;
    top: 0;
    z-index: 1;
    backdrop-filter: blur(6px);
  }
  .gdot {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: var(--gc);
  }
  .gname {
    font-size: var(--fs-lg);
    font-family: var(--font-display);
  }
  .gbadge {
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--gc) 18%, transparent);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .gline {
    flex: 1;
    height: 1px;
    margin-left: var(--s2);
    background: color-mix(in srgb, var(--gc) 30%, transparent);
  }

  .row {
    position: relative;
    height: 40px;
    cursor: default;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .row:hover {
    background: var(--hover);
  }
  .row.cur {
    background: var(--row-sel);
  }
  .row.cur::before {
    content: "";
    position: absolute;
    left: 0;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 3px;
    background: var(--accent);
  }
  .row:not(.on) .c-name,
  .row:not(.on) .c-num,
  .row:not(.on) .c-own {
    opacity: 0.5;
  }
  .nm {
    flex: 0 1 auto;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-md);
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .nm:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
    text-decoration-color: var(--line-3);
  }
  .nx {
    flex: 1 1 0;
    font-size: var(--fs-sm);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .na {
    color: var(--faint);
    padding-left: var(--s2);
  }

  .art {
    display: grid;
    place-items: center;
    flex: none;
    overflow: hidden;
    background: var(--bg-2);
    color: var(--muted);
    font-weight: 600;
  }
  .art.sm {
    width: 24px;
    height: 24px;
    border-radius: var(--r-xs);
    font-size: 10px;
  }
  .art.lg {
    width: 56px;
    height: 56px;
    border-radius: var(--r);
    font-size: var(--fs-md);
  }
  .art.lib {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .select.cell {
    height: 28px;
    width: 100%;
    padding: 0 var(--s6) 0 var(--s2);
    background-position: right var(--s2) center;
    font-size: var(--fs-sm);
    border-color: transparent;
    background-color: transparent;
  }
  .row:hover .select.cell:not(:disabled),
  .select.cell:focus {
    border-color: var(--line-2);
    background-color: var(--surface);
  }
  .select.cell:disabled {
    opacity: 0.4;
  }
  .props .select.cell {
    border-color: var(--line-2);
    background-color: var(--surface);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s2);
    padding: var(--s8);
    color: var(--muted);
  }

  /* --- detail --- */
  .detail {
    overflow-y: auto;
  }
  .dwrap {
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    padding: var(--s4);
  }
  .tips {
    padding: var(--s3) var(--s4);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--bg);
  }
  .tiph {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-bottom: var(--s2);
    font-weight: 600;
  }
  .tips p {
    display: flex;
    align-items: baseline;
    gap: var(--s2);
    margin-top: 6px;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .tips p :global(svg) {
    flex: none;
    color: var(--accent);
    transform: translateY(2px);
  }
  .dsum {
    display: flex;
    flex-direction: column;
  }
  .drow {
    display: flex;
    justify-content: space-between;
    padding: var(--s2) 0;
    font-size: var(--fs-sm);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .drow + .drow {
    border-top: 1px solid var(--line);
  }
  .drow span:last-child {
    color: var(--text);
  }

  .dh {
    display: flex;
    align-items: flex-start;
    gap: var(--s3);
  }
  .dt {
    flex: 1;
    min-width: 0;
  }
  .dt h2 {
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    line-height: 26px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .dt p {
    margin-top: 2px;
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .tb {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    flex: none;
    border: 0;
    border-radius: var(--r);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .tb:hover {
    background: var(--hover);
    color: var(--text);
  }

  .mini {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s2);
  }
  .mt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--s3);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--bg);
  }
  .ml {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .mv {
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-variant-numeric: tabular-nums;
  }

  .props {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr);
    align-items: center;
    gap: var(--s2) var(--s3);
    margin: 0;
    font-size: var(--fs-sm);
  }
  .props dt {
    color: var(--muted);
    align-self: start;
    padding-top: 5px;
  }
  .props dd {
    margin: 0;
    min-width: 0;
  }
  .dn {
    color: var(--muted);
  }

  .dlist {
    border-top: 1px solid var(--line);
    padding-top: var(--s2);
  }
  .tl {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .tl li {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) 40px;
    align-items: center;
    gap: var(--s2);
    padding: 5px 0;
    font-size: var(--fs-sm);
  }
  .tn,
  .td {
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }
  .td {
    text-align: right;
  }
  .tw {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .tt,
  .ta {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ta {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .more {
    margin-top: var(--s2);
    font-size: var(--fs-sm);
    color: var(--faint);
  }

  @media (max-width: 1180px) {
    .table {
      --cols: 40px minmax(0, 1fr) 64px 0 132px 120px;
    }
    .c-own {
      visibility: hidden;
    }
    .main {
      grid-template-columns: minmax(0, 1fr) 300px;
    }
  }
  @media (max-width: 900px) {
    .main {
      grid-template-columns: minmax(0, 1fr);
    }
    .detail {
      display: none;
    }
    .tiles {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .tile:nth-child(3) {
      border-left: 0;
    }
    .tile:nth-child(n + 3) {
      border-top: 1px solid var(--line);
    }
  }
</style>
