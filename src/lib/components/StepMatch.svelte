<script lang="ts">
  import { onMount } from "svelte";
  import { slide } from "svelte/transition";
  import { dur as mdur, easeOut } from "$lib/motion.svelte";
  import { app, trackKey, errMessage } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { updater } from "$lib/updater.svelte";
  import { t, num, i18n, type Key } from "$lib/i18n/index.svelte";
  import type { MatchResult, YtmSong } from "$lib/types";
  import Icon from "./Icon.svelte";

  type Filter = "all" | "matched" | "uncertain" | "not_found" | "review";
  let filter = $state<Filter>("all");
  let limit = $state(150);
  let openKey = $state<string | null>(null);
  let searchQ = $state("");
  let searching = $state(false);
  let searchRes = $state<YtmSong[] | null>(null);

  async function start() {
    const tracks = app.unmatchedTracks;
    // An update install closes the app; never start a job under it.
    if (!tracks.length || app.matching || updater.status === "downloading") return;
    const jobId = api.newJobId();
    app.matchJobId = jobId;
    app.matchTotal = tracks.length;
    app.matchDone = 0;
    const un = await api.onMatchProgress((p) => {
      if (p.jobId !== jobId) return;
      const src = tracks[p.index] ?? p.result.source;
      app.matchCache[trackKey(src)] = p.result;
      app.matchDone = p.done;
    });
    try {
      const res = await api.matchTracks(jobId, tracks);
      res.forEach((r, i) => {
        const src = tracks[i] ?? r.source;
        app.matchCache[trackKey(src)] = r;
      });
      app.matchDone = tracks.length;
    } catch (e) {
      const kind = e && typeof e === "object" && "kind" in e ? String(e.kind) : "";
      if (kind === "cancelled") app.toast("info", t("match.cancelled"), t("match.cancelledBody"));
      else app.error(e, t("match.error"));
    } finally {
      un();
      app.matchJobId = null;
    }
  }

  async function cancel() {
    if (app.matchJobId) {
      try {
        await api.cancelJob(app.matchJobId);
      } catch (e) {
        app.error(e);
      }
    }
  }

  onMount(() => {
    if (!app.matching && app.unmatchedTracks.length) start();
  });

  type Eff = "matched" | "uncertain" | "not_found" | "chosen" | "skipped" | "pending";
  function effective(key: string, r: MatchResult | null): Eff {
    if (!r) return "pending";
    if (key in app.decisions) return app.decisions[key] ? "chosen" : "skipped";
    if (r.manual) return r.best && r.status === "matched" ? "chosen" : "skipped";
    return r.status;
  }

  const counts = $derived.by(() => {
    const c = { matched: 0, uncertain: 0, not_found: 0, chosen: 0, skipped: 0, pending: 0 };
    for (const row of app.matchRows) c[effective(row.key, row.result)]++;
    return c;
  });

  const visible = $derived.by(() => {
    return app.matchRows
      .map((row, i) => ({ ...row, i, eff: effective(row.key, row.result) }))
      .filter((row) => {
        if (filter === "all") return true;
        if (filter === "review") return row.eff === "uncertain" || row.eff === "not_found";
        if (filter === "matched") return row.eff === "matched" || row.eff === "chosen";
        if (filter === "not_found") return row.eff === "not_found" || row.eff === "skipped";
        return row.eff === filter;
      });
  });

  const progress = $derived(app.matchTotal ? app.matchDone / app.matchTotal : app.matchRows.length ? 1 : 0);
  const total = $derived(app.matchRows.length);
  const ready = $derived(total - counts.pending);
  const pct = $derived(total ? Math.round((ready / total) * 100) : 0);
  // Turkish puts the sign first (%92); Intl knows each locale's order.
  const pctFmt = $derived(new Intl.NumberFormat(i18n.tag, { style: "percent", maximumFractionDigits: 0 }));

  const TABS: { id: Filter; k: Key; n: () => number }[] = [
    { id: "all", k: "match.tab.all", n: () => total },
    { id: "review", k: "match.tab.review", n: () => counts.uncertain + counts.not_found },
    { id: "matched", k: "match.tab.matched", n: () => counts.matched + counts.chosen },
    { id: "uncertain", k: "match.tab.uncertain", n: () => counts.uncertain },
    { id: "not_found", k: "match.tab.notFound", n: () => counts.not_found + counts.skipped },
  ];

  const PILL: Record<Eff, { cls: string; k: Key }> = {
    matched: { cls: "ok", k: "match.st.matched" },
    uncertain: { cls: "warn", k: "match.st.uncertain" },
    not_found: { cls: "bad", k: "match.st.notFound" },
    chosen: { cls: "ok", k: "match.st.chosen" },
    skipped: { cls: "neutral", k: "match.st.skipped" },
    pending: { cls: "neutral", k: "match.st.pending" },
  };

  function toggle(key: string, r: MatchResult) {
    if (openKey === key) {
      openKey = null;
      return;
    }
    openKey = key;
    searchQ = `${r.source.artists[0] ?? ""} ${r.source.title}`.trim();
    searchRes = null;
  }

  function choose(key: string, r: MatchResult, s: YtmSong | null) {
    app.decisions[key] = s;
    openKey = null;
    api.chooseMatch(r.key, s).catch((e) => app.error(e, t("match.rememberError")));
  }
  function reset(key: string) {
    delete app.decisions[key];
  }

  async function runSearch(e: Event) {
    e.preventDefault();
    if (!searchQ.trim()) return;
    searching = true;
    try {
      searchRes = await api.searchAlternatives(searchQ.trim());
    } catch (err) {
      app.toast("error", t("match.searchError"), errMessage(err));
    } finally {
      searching = false;
    }
  }

  function dur(ms: number | null | undefined) {
    if (!ms) return "";
    const s = Math.round(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  function shown(key: string, r: MatchResult): YtmSong | null {
    return key in app.decisions ? app.decisions[key] : r.best;
  }
</script>

<div class="prog card">
  <div class="ph">
    <div>
      <div class="big">
        {#if app.matching}
          <span>{pctFmt.format(progress)}</span>
        {:else}
          <span>{pctFmt.format(pct / 100)}</span>
        {/if}
      </div>
      <div class="muted">
        {#if app.matching}
          {t("match.running", { done: app.matchDone, total: app.matchTotal })}
        {:else if counts.pending}
          {t("match.pending", { n: counts.pending })}
        {:else}
          {t("match.doneSummary", { n: total })}
        {/if}
      </div>
    </div>
    <div class="spacer"></div>
    <div class="kpis">
      <div class="kpi ok"><span>{num(counts.matched + counts.chosen)}</span>{t("match.st.matched")}</div>
      <div class="kpi warn"><span>{num(counts.uncertain)}</span>{t("match.st.uncertain")}</div>
      <div class="kpi bad"><span>{num(counts.not_found)}</span>{t("match.st.notFound")}</div>
    </div>
    {#if app.matching}
      <button class="btn danger" onclick={cancel}><Icon name="stop" size={14} /> {t("common.cancel")}</button>
    {:else if counts.pending}
      <button class="btn primary" onclick={start} disabled={updater.status === "downloading"}><Icon name="refresh" size={16} /> {t("match.continue")}</button>
    {/if}
  </div>
  <div
    class="bar"
    role="progressbar"
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={app.matching ? Math.round(progress * 100) : pct}
    aria-label={t("match.progressLabel")}
  >
    <div class={["fill", { live: app.matching }]} style:transform="scaleX({app.matching ? progress : pct / 100})"></div>
  </div>
</div>

<div class="tabs" role="tablist" aria-label={t("match.filterLabel")}>
  {#each TABS as tab (tab.id)}
    <button
      class={["tab", { on: filter === tab.id }]}
      role="tab"
      aria-selected={filter === tab.id}
      onclick={() => {
        filter = tab.id;
        limit = 150;
      }}
    >
      {t(tab.k)} <span class="cnt">{num(tab.n())}</span>
    </button>
  {/each}
</div>

<div class="table card" role="table" aria-label={t("match.tableLabel")}>
  <div class="tr th" role="row">
    <span role="columnheader">#</span>
    <span role="columnheader">{t("match.col.source")}</span>
    <span role="columnheader" aria-hidden="true"></span>
    <span role="columnheader">{t("match.col.match")}</span>
    <span role="columnheader">{t("match.col.status")}</span>
    <span role="columnheader"><span class="sr-only">{t("match.col.actions")}</span></span>
  </div>
  {#each visible.slice(0, limit) as row (row.key)}
    {const r = $derived(row.result)}
    {const s = $derived(r ? shown(row.key, r) : null)}
    <div class={["tr", { open: openKey === row.key }]} role="row">
      <span class="idx" role="cell">{row.i + 1}</span>
      <span class="cell src" role="cell">
        <span class="t1">{row.track.title}</span>
        <span class="t2">{row.track.artists.join(", ")}</span>
      </span>
      <span class="arrow" role="cell" aria-hidden="true"><Icon name="arrowRight" size={14} /></span>
      <span class="cell" role="cell">
        {#if !r}
          <span class="shimmer"></span>
        {:else if s && row.eff !== "skipped" && row.eff !== "not_found"}
          <span class="t1">{s.title}</span>
          <span class="t2">{s.artists.join(", ")}{#if s.durationMs}<span class="dim">{"  "}{dur(s.durationMs)}</span>{/if}</span>
        {:else}
          <span class="t2 faint">—</span>
        {/if}
      </span>
      <span class="cell st" role="cell">
        <span class="pill {PILL[row.eff].cls}">{t(PILL[row.eff].k)}</span>
        {#if r && (row.eff === "matched" || row.eff === "uncertain" || r.cached)}
          <span class="stm">
            {#if row.eff === "matched" || row.eff === "uncertain"}
              <span class="conf">{pctFmt.format(r.confidence)}</span>
            {/if}
            {#if r.cached}<span class="cached" title={t("match.cachedHint")}>{t("match.cached")}</span>{/if}
          </span>
        {/if}
      </span>
      <span class="cell act" role="cell">
        {#if r}
          <button
            class="btn sm ghost"
            onclick={() => toggle(row.key, r)}
            aria-expanded={openKey === row.key}
            disabled={app.matching}
          >
            {openKey === row.key
              ? t("common.close")
              : row.eff === "uncertain" || row.eff === "not_found"
                ? t("match.review")
                : t("match.change")}
          </button>
        {/if}
      </span>
    </div>
    {#if r && openKey === row.key}
      <div class="fix" transition:slide={{ duration: mdur(220), easing: easeOut }}>
        <div class="fix-cols">
          <div>
            <div class="fx-h">{t("match.candidates")}</div>
            <ul class="cands">
              {#each [r.best, ...r.alternatives].filter((x): x is YtmSong => !!x) as c (c.videoId)}
                <li>
                  <button class={["cand", { sel: s?.videoId === c.videoId && row.eff !== "skipped" }]} onclick={() => choose(row.key, r, c)}>
                    <span class="radio"></span>
                    <span class="cm">
                      <span class="t1">{c.title}</span>
                      <span class="t2">{c.artists.join(", ")}{#if c.album}{" · "}{c.album}{/if}</span>
                    </span>
                    <span class="dim">{dur(c.durationMs)}</span>
                  </button>
                </li>
              {:else}
                <li class="faint small">{t("match.noCandidates")}</li>
              {/each}
            </ul>
          </div>
          <div>
            <div class="fx-h">{t("match.customSearch")}</div>
            <form class="sform" onsubmit={runSearch}>
              <input class="input" bind:value={searchQ} aria-label={t("match.customSearch")} />
              <button class="btn" type="submit" disabled={searching}>
                {#if searching}<span class="spinner"></span>{:else}<Icon name="search" size={15} />{/if}
                {t("common.search")}
              </button>
            </form>
            {#if searchRes}
              <ul class="cands">
                {#each searchRes as c (c.videoId)}
                  <li>
                    <button class={["cand", { sel: s?.videoId === c.videoId }]} onclick={() => choose(row.key, r, c)}>
                      <span class="radio"></span>
                      <span class="cm">
                        <span class="t1">{c.title}</span>
                        <span class="t2">{c.artists.join(", ")}</span>
                      </span>
                      <span class="dim">{dur(c.durationMs)}</span>
                    </button>
                  </li>
                {:else}
                  <li class="faint small">{t("match.noResults")}</li>
                {/each}
              </ul>
            {/if}
          </div>
        </div>
        <div class="fix-foot">
          {#if row.key in app.decisions}
            <button class="btn sm ghost" onclick={() => reset(row.key)}><Icon name="refresh" size={14} /> {t("match.resetChoice")}</button>
          {/if}
          <div class="spacer"></div>
          <button class="btn sm" onclick={() => choose(row.key, r, null)}><Icon name="skip" size={14} /> {t("match.skip")}</button>
          <button class="btn sm ghost" onclick={() => (openKey = null)}>{t("common.close")}</button>
        </div>
      </div>
    {/if}
  {:else}
    <div class="none muted">{t("match.emptyFilter")}</div>
  {/each}
  {#if visible.length > limit}
    <div class="morebar">
      <button class="btn sm" onclick={() => (limit += 300)}>{t("match.showMore", { n: visible.length - limit })}</button>
    </div>
  {/if}
</div>

<style>
  .spacer {
    flex: 1;
  }
  .prog {
    padding: var(--s4) var(--s5) var(--s5);
    margin-bottom: var(--s6);
  }
  .ph {
    display: flex;
    align-items: center;
    gap: var(--s5);
    flex-wrap: wrap;
  }
  .ph .muted {
    font-size: var(--fs-sm);
    font-variant-numeric: tabular-nums;
  }
  .big {
    font-family: var(--font-display);
    font-size: var(--fs-2xl);
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 36px;
    font-variant-numeric: tabular-nums;
  }
  .kpis {
    display: flex;
    gap: var(--s6);
    padding-right: var(--s2);
  }
  .kpi {
    display: flex;
    flex-direction: column;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .kpi span {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: 600;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .kpi.ok span {
    color: var(--ok);
  }
  .kpi.warn span {
    color: var(--warn);
  }
  .kpi.bad span {
    color: var(--bad);
  }
  .bar {
    margin-top: var(--s4);
    height: 6px;
    border-radius: 99px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transform-origin: left center;
    transition: transform 0.45s var(--ease);
    will-change: transform;
  }

  .tabs {
    display: flex;
    gap: 2px;
    margin-bottom: var(--s3);
    padding: 3px;
    border-radius: var(--r);
    background: var(--bg-2);
    width: fit-content;
    max-width: 100%;
    overflow-x: auto;
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: var(--fs-sm);
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .tab:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-xs);
  }
  .cnt {
    font-size: var(--fs-xs);
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }

  /* Sized for the ~750px column: the two title columns share what is left
     after the fixed index, arrow, status and action columns. */
  .table {
    --idx-w: 28px;
    overflow: hidden;
  }
  .tr {
    display: grid;
    grid-template-columns: var(--idx-w) minmax(0, 1fr) 14px minmax(0, 1fr) 120px 84px;
    align-items: center;
    gap: var(--s2);
    padding: var(--s2) var(--s4);
    border-bottom: 1px solid var(--line);
  }
  .tr.open {
    background: var(--accent-soft);
  }
  .th {
    font-size: var(--fs-xs);
    font-weight: 500;
    color: var(--muted);
    padding-top: var(--s2);
    padding-bottom: var(--s2);
    background: var(--bg-2);
  }
  .idx {
    color: var(--faint);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .cell {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .t1,
  .t2 {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t1 {
    font-weight: 500;
    font-size: var(--fs-md);
  }
  .t2 {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .dim {
    color: var(--faint);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
    white-space: pre;
  }
  .arrow {
    color: var(--faint);
  }
  /* Pill on top, confidence and cache note under it: every row keeps the
     same two-line height as the title cells. */
  .st {
    align-items: flex-start;
    gap: 2px;
  }
  .stm {
    display: flex;
    gap: var(--s2);
    line-height: 16px;
    white-space: nowrap;
  }
  .conf {
    font-size: var(--fs-xs);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .cached {
    font-size: var(--fs-xs);
    font-weight: 500;
    color: var(--info);
  }
  .act {
    align-items: flex-end;
  }
  .act .btn {
    min-width: 72px;
  }
  .shimmer {
    display: block;
    height: 10px;
    width: 70%;
    border-radius: var(--r-xs);
    background: linear-gradient(90deg, var(--bg-2), var(--surface-3), var(--bg-2));
    background-size: 200% 100%;
    animation: flow 1.4s linear infinite;
  }
  @keyframes flow {
    from {
      background-position: 0% 0;
    }
    to {
      background-position: 200% 0;
    }
  }

  /* Starts under the Spotify title; candidates, then a custom search. */
  .fix {
    padding: var(--s4) var(--s4) var(--s4) calc(var(--s4) + var(--idx-w) + var(--s2));
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .fix-cols {
    display: flex;
    flex-direction: column;
    gap: var(--s4);
  }
  .fx-h {
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-2);
    margin-bottom: var(--s2);
  }
  .cands {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  /* One list, hairlines between items; no box per candidate. */
  .cands li + li {
    border-top: 1px solid var(--line);
  }
  .sform + .cands {
    margin-top: var(--s2);
  }
  .cand {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s2);
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .cand:active {
    transform: scale(0.99);
    transition-duration: 60ms;
  }
  .cand:hover {
    background: var(--hover);
  }
  .cand.sel {
    background: var(--accent-soft);
  }
  .cand:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .radio {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1.5px solid var(--check);
    background: var(--surface);
    transition: border var(--t-fast) var(--ease);
  }
  .cand.sel .radio {
    border: 5px solid var(--accent);
  }
  .cm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .sform {
    display: flex;
    gap: var(--s2);
  }
  .sform .input {
    height: 32px;
  }
  .fix-foot {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-top: var(--s3);
  }
  .small {
    font-size: var(--fs-sm);
  }
  .none {
    padding: var(--s8);
    text-align: center;
  }
  .morebar {
    padding: var(--s3);
    display: flex;
    justify-content: center;
  }

</style>
