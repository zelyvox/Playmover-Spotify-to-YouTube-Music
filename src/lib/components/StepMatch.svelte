<script lang="ts">
  import { onMount } from "svelte";
  import { slide } from "svelte/transition";
  import { dur as mdur, easeOut } from "$lib/motion.svelte";
  import { app, trackKey, errMessage } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { updater } from "$lib/updater.svelte";
  import { t, num, type Key } from "$lib/i18n/index.svelte";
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
          <span class="grad-text">{num(Math.round(progress * 100))}%</span>
        {:else}
          <span class="grad-text">{pct}%</span>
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
    <div class="fill" class:live={app.matching} style:transform="scaleX({app.matching ? progress : pct / 100})"></div>
  </div>
</div>

<div class="tabs" role="tablist" aria-label={t("match.filterLabel")}>
  {#each TABS as tab (tab.id)}
    <button
      class="tab"
      class:on={filter === tab.id}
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
    {@const r = row.result}
    {@const s = r ? shown(row.key, r) : null}
    <div class="tr" class:open={openKey === row.key} role="row">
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
          <span class="t2">{s.artists.join(", ")}{#if s.durationMs}<span class="dim">{" · "}{dur(s.durationMs)}</span>{/if}</span>
        {:else}
          <span class="t2 faint">—</span>
        {/if}
      </span>
      <span class="cell st" role="cell">
        <span class="pill {PILL[row.eff].cls}">{t(PILL[row.eff].k)}</span>
        {#if r && (row.eff === "matched" || row.eff === "uncertain")}
          <span class="conf">{Math.round(r.confidence * 100)}%</span>
        {/if}
        {#if r?.cached}<span class="cached" title={t("match.cachedHint")}>{t("match.cached")}</span>{/if}
      </span>
      <span class="cell act" role="cell">
        {#if r}
          <button
            class="btn sm"
            class:ghost={row.eff === "matched" || row.eff === "chosen"}
            onclick={() => toggle(row.key, r)}
            aria-expanded={openKey === row.key}
            disabled={app.matching}
          >
            {row.eff === "uncertain" || row.eff === "not_found" ? t("match.review") : t("match.change")}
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
                  <button class="cand" class:sel={s?.videoId === c.videoId && row.eff !== "skipped"} onclick={() => choose(row.key, r, c)}>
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
                    <button class="cand" class:sel={s?.videoId === c.videoId} onclick={() => choose(row.key, r, c)}>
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
    padding: 18px 20px 20px;
    margin-bottom: 16px;
  }
  .ph {
    display: flex;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
  }
  .big {
    font-family: var(--font-display);
    font-size: 34px;
    font-weight: 700;
    letter-spacing: -0.03em;
    line-height: 1.1;
    font-variant-numeric: tabular-nums;
  }
  .kpis {
    display: flex;
    gap: 8px;
  }
  .kpi {
    display: flex;
    flex-direction: column;
    min-width: 92px;
    padding: 8px 12px;
    border-radius: 11px;
    font-size: 12px;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.025);
    border: 1px solid var(--line);
  }
  .kpi span {
    font-family: var(--font-display);
    font-size: 19px;
    font-weight: 650;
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
    margin-top: 16px;
    height: 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.06);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: inherit;
    background: var(--grad);
    transform-origin: left center;
    transition: transform 0.45s var(--ease);
    will-change: transform;
  }
  .fill.live {
    background-size: 200% 100%;
    animation: flow 2.4s linear infinite;
  }
  @keyframes flow {
    from {
      background-position: 0% 0;
    }
    to {
      background-position: 200% 0;
    }
  }

  .tabs {
    display: flex;
    gap: 4px;
    margin-bottom: 12px;
    padding: 4px;
    border-radius: 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    width: fit-content;
    max-width: 100%;
    overflow-x: auto;
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 9px;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: 13px;
    font-weight: 550;
    cursor: pointer;
    white-space: nowrap;
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.on {
    background: var(--surface-3);
    color: var(--text);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.05) inset;
  }
  .cnt {
    font-size: 11.5px;
    padding: 0 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .table {
    border-radius: 14px;
    overflow: hidden;
  }
  .tr {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 22px minmax(0, 1fr) 196px 92px;
    align-items: center;
    gap: 12px;
    padding: 9px 14px;
    border-bottom: 1px solid var(--line);
  }
  .tr.open {
    background: rgba(159, 140, 255, 0.05);
  }
  .th {
    font-size: 11.5px;
    font-weight: 650;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--faint);
    padding-top: 11px;
    padding-bottom: 11px;
    background: rgba(255, 255, 255, 0.015);
  }
  .idx {
    color: var(--faint);
    font-size: 12px;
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
    font-weight: 550;
    font-size: 13.5px;
  }
  .t2 {
    font-size: 12.5px;
    color: var(--muted);
  }
  .dim {
    color: var(--faint);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .arrow {
    color: var(--faint);
  }
  .st {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .conf {
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .cached {
    font-size: 10.5px;
    font-weight: 650;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    color: var(--a2);
    padding: 1px 6px;
    border-radius: 6px;
    border: 1px solid rgba(79, 184, 232, 0.3);
  }
  .act {
    align-items: flex-end;
  }
  .shimmer {
    display: block;
    height: 10px;
    width: 70%;
    border-radius: 6px;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.04), rgba(255, 255, 255, 0.1), rgba(255, 255, 255, 0.04));
    background-size: 200% 100%;
    animation: flow 1.4s linear infinite;
  }

  .fix {
    padding: 14px 18px 14px 66px;
    border-bottom: 1px solid var(--line);
    background: rgba(159, 140, 255, 0.04);
  }
  .fix-cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 22px;
  }
  .fx-h {
    font-size: 12px;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
    margin-bottom: 8px;
  }
  .cands {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .sform + .cands {
    margin-top: 8px;
  }
  .cand {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid transparent;
    background: rgba(255, 255, 255, 0.025);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .cand:hover {
    background: rgba(255, 255, 255, 0.05);
  }
  .cand.sel {
    border-color: rgba(159, 140, 255, 0.5);
    background: rgba(159, 140, 255, 0.1);
  }
  .radio {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1.5px solid rgba(255, 255, 255, 0.3);
  }
  .cand.sel .radio {
    border: 5px solid var(--a3);
  }
  .cm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .sform {
    display: flex;
    gap: 8px;
  }
  .sform .input {
    height: 34px;
  }
  .sform .btn {
    --bh: 34px;
  }
  .fix-foot {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }
  .small {
    font-size: 12.5px;
  }
  .none {
    padding: 28px;
    text-align: center;
  }
  .morebar {
    padding: 12px;
    display: flex;
    justify-content: center;
  }

  @media (max-width: 1060px) {
    .tr {
      grid-template-columns: 32px minmax(0, 1fr) 16px minmax(0, 1fr) 150px 84px;
      gap: 8px;
    }
    .conf {
      display: none;
    }
    .fix {
      padding-left: 18px;
    }
    .fix-cols {
      grid-template-columns: 1fr;
    }
  }

  .tab {
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease),
      border-color var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      box-shadow var(--t) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .tab:active:not(:disabled) {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }

  .cand {
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease),
      border-color var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      box-shadow var(--t) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .cand:active:not(:disabled) {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
</style>
