<script lang="ts">
  // Matching step, Argus layout: status tiles on top (the last one carries the
  // live progress), a table grouped by status (uncertain first: it needs the
  // user), and a detail pane where the row in focus is reviewed.
  import { onMount, tick } from "svelte";
  import { fade } from "svelte/transition";
  import { dur as mdur } from "$lib/motion.svelte";
  import { app, trackKey, errMessage } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { updater } from "$lib/updater.svelte";
  import { t, num, i18n, type Key } from "$lib/i18n/index.svelte";
  import type { MatchResult, Track, YtmSong } from "$lib/types";
  import { Eta, etaText } from "$lib/eta.svelte";
  import Icon from "./Icon.svelte";
  import { fx } from "$lib/fx.svelte";

  type Filter = "all" | "matched" | "uncertain" | "not_found" | "review";
  let filter = $state<Filter>("all");
  let limit = $state(150);
  /** The row in the detail pane. */
  let openKey = $state<string | null>(null);
  let searchQ = $state("");
  let searching = $state(false);
  let searchRes = $state<YtmSong[] | null>(null);
  let tbody: HTMLElement | undefined = $state();

  const start = () => run(app.unmatchedTracks);
  /** Search again what a dropped connection or a rate limit cut off. */
  const retryFailed = () => run(app.failedTracks);

  async function run(tracks: Track[]) {
    // An update install closes the app; never start a job under it.
    if (!tracks.length || app.matching || updater.status === "downloading") return;
    const jobId = api.newJobId();
    app.matchJobId = jobId;
    app.matchTotal = tracks.length;
    app.matchDone = 0;
    const un = await api.onMatchProgress((p) => {
      // A late event of a job the library was swapped under is not ours any more.
      if (p.jobId !== jobId || app.matchJobId !== jobId) return;
      const src = tracks[p.index] ?? p.result.source;
      app.matchCache[trackKey(src)] = p.result;
      app.matchDone = p.done;
      app.matchTotal = p.total;
    });
    try {
      const res = await api.matchTracks(jobId, tracks);
      if (app.matchJobId !== jobId) return;
      res.forEach((r, i) => {
        const src = tracks[i] ?? r.source;
        app.matchCache[trackKey(src)] = r;
      });
      app.matchDone = app.matchTotal;
      const failed = res.filter((r) => r.searchFailed).length;
      if (failed) app.toast("error", t("match.failedTitle", { n: failed }), t("match.failedBody"), 9000);
    } catch (e) {
      const kind = e && typeof e === "object" && "kind" in e ? String(e.kind) : "";
      if (kind === "cancelled") app.toast("info", t("match.cancelled"), t("match.cancelledBody"));
      else app.error(e, t("match.error"));
    } finally {
      un();
      if (app.matchJobId === jobId) app.matchJobId = null;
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

  type Row = { key: string; track: Track; result: MatchResult | null; i: number; eff: Eff };
  const rows: Row[] = $derived(app.matchRows.map((row, i) => ({ ...row, i, eff: effective(row.key, row.result) })));

  const counts = $derived.by(() => {
    const c = { matched: 0, uncertain: 0, not_found: 0, chosen: 0, skipped: 0, pending: 0 };
    for (const row of rows) c[row.eff]++;
    return c;
  });

  const visible = $derived(
    rows.filter((row) => {
      if (filter === "all") return true;
      if (filter === "review") return row.eff === "uncertain" || row.eff === "not_found";
      if (filter === "matched") return row.eff === "matched" || row.eff === "chosen";
      if (filter === "not_found") return row.eff === "not_found" || row.eff === "skipped";
      return row.eff === filter;
    }),
  );

  // Groups, in the order they need the user: uncertain first.
  const GROUPS: { id: string; k: Key; c: string; effs: Eff[] }[] = [
    { id: "uncertain", k: "match.st.uncertain", c: "var(--warn)", effs: ["uncertain"] },
    { id: "not_found", k: "match.st.notFound", c: "var(--bad)", effs: ["not_found"] },
    { id: "skipped", k: "match.st.skipped", c: "var(--faint)", effs: ["skipped"] },
    { id: "matched", k: "match.st.matched", c: "var(--ok)", effs: ["matched", "chosen"] },
    { id: "pending", k: "match.st.pending", c: "var(--faint)", effs: ["pending"] },
  ];
  /** Groups with the rows they show; `limit` caps the rows across all groups. */
  const grouped = $derived.by(() => {
    let budget = limit;
    const out: { id: string; k: Key; c: string; total: number; rows: Row[] }[] = [];
    for (const g of GROUPS) {
      const all = visible.filter((r) => g.effs.includes(r.eff));
      const shown = all.slice(0, Math.max(0, budget));
      budget -= shown.length;
      if (shown.length) out.push({ id: g.id, k: g.k, c: g.c, total: all.length, rows: shown });
    }
    return out;
  });
  /** Rows in screen order (for arrow keys and "next to review"). */
  const flat = $derived(grouped.flatMap((g) => g.rows));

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

  function setFilter(f: Filter) {
    filter = f;
    limit = 150;
  }

  function openRow(key: string, r: MatchResult) {
    openKey = key;
    searchQ = `${r.source.artists[0] ?? ""} ${r.source.title}`.trim();
    searchRes = null;
  }
  function toggle(key: string, r: MatchResult) {
    if (openKey === key) openKey = null;
    else openRow(key, r);
  }
  /** Clicks on the row's own buttons are handled by those buttons. */
  function rowClick(e: MouseEvent, row: Row) {
    if ((e.target as HTMLElement).closest("button") || !row.result) return;
    toggle(row.key, row.result);
  }

  /** The next row (after `key`, wrapping) that still needs a look. */
  function nextToReview(key: string): Row | null {
    const at = flat.findIndex((r) => r.key === key);
    const order = [...flat.slice(at + 1), ...flat.slice(0, Math.max(0, at))];
    return order.find((r) => r.result && (r.eff === "uncertain" || r.eff === "not_found")) ?? null;
  }

  function choose(key: string, r: MatchResult, s: YtmSong | null) {
    const was = rows.find((x) => x.key === key)?.eff;
    const next = was === "uncertain" || was === "not_found" ? nextToReview(key) : null;
    // A confirmed song throws a few notes from the button that confirmed it
    // (or its row, when a key did it). Measured before the row re-renders.
    if (s) {
      const btn = document.activeElement instanceof HTMLButtonElement ? document.activeElement : null;
      fx.burst("ok", btn ?? document.querySelector(`.row[data-k="${CSS.escape(key)}"]`));
    }
    app.decisions[key] = s;
    api.chooseMatch(r.key, s).catch((e) => app.error(e, t("match.rememberError")));
    // Reviewing walks on to the next row that needs it.
    if (next?.result) openRow(next.key, next.result);
  }
  function reset(key: string, r: MatchResult) {
    delete app.decisions[key];
    // The app remembers picks for later runs; take this one back there too.
    api.restoreMatch(r).catch((e) => app.error(e, t("match.rememberError")));
  }

  /** Without repeats: the rows are keyed by video. */
  function distinct(list: YtmSong[]): YtmSong[] {
    const seen = new Set<string>();
    return list.filter((s) => !seen.has(s.videoId) && !!seen.add(s.videoId));
  }

  /** Enter confirms the suggestion, 1-9 pick a candidate, S skips. */
  function onPaneKey(e: KeyboardEvent) {
    if (!cur || app.matching || e.ctrlKey || e.metaKey || e.altKey) return;
    const el = e.target as HTMLElement | null;
    if (el?.closest("input, textarea, select")) return;
    if (e.key === "Enter") {
      // A focused button handles Enter itself.
      if (el?.closest("button") || !cur.s) return;
      e.preventDefault();
      choose(cur.key, cur.r, cur.s);
    } else if (/^[1-9]$/.test(e.key)) {
      const c = cur.cands[Number(e.key) - 1];
      if (!c) return;
      e.preventDefault();
      choose(cur.key, cur.r, c);
    } else if (e.key === "s" || e.key === "S") {
      e.preventDefault();
      choose(cur.key, cur.r, null);
    }
  }

  // Remaining time: one estimator per mounted step.
  const eta = new Eta();
  $effect(() => {
    if (!app.matching) return;
    if (app.matchDone === 0) eta.reset();
    eta.push(app.matchDone, app.matchTotal);
  });

  async function runSearch(e: Event) {
    e.preventDefault();
    if (!searchQ.trim()) return;
    searching = true;
    try {
      const key = openKey;
      const res = distinct(await api.searchAlternatives(searchQ.trim()));
      // The user may have moved on to another song meanwhile.
      if (openKey === key) searchRes = res;
    } catch (err) {
      app.toast("error", t("match.searchError"), errMessage(err));
    } finally {
      searching = false;
    }
  }

  /** Up and down move the row in focus, like a list view. */
  async function onKey(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const list = flat.filter((r) => r.result);
    if (!list.length) return;
    e.preventDefault();
    const at = list.findIndex((r) => r.key === openKey);
    const to = at < 0 ? 0 : Math.min(list.length - 1, Math.max(0, at + (e.key === "ArrowDown" ? 1 : -1)));
    const row = list[to];
    if (!row.result) return;
    openRow(row.key, row.result);
    await tick();
    const btn = tbody?.querySelector<HTMLElement>(`[data-k="${CSS.escape(row.key)}"] .nm`);
    btn?.focus();
    btn?.scrollIntoView({ block: "nearest" });
  }

  function dur(ms: number | null | undefined) {
    if (!ms) return "";
    const s = Math.round(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
  /** Signed length difference, YouTube Music minus Spotify. */
  function durDiff(a: number | null | undefined, b: number | null | undefined) {
    if (!a || !b) return "—";
    const d = Math.round((b - a) / 1000);
    if (!d) return "0:00";
    const s = Math.abs(d);
    return `${d > 0 ? "+" : "−"}${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  function shown(key: string, r: MatchResult): YtmSong | null {
    return key in app.decisions ? app.decisions[key] : r.best;
  }

  /** The row in the pane, with its (always present) result. */
  const cur = $derived.by(() => {
    const row = openKey ? rows.find((x) => x.key === openKey) : undefined;
    if (!row || !row.result) return null;
    const r = row.result;
    const s = shown(row.key, r);
    const hasMatch = !!s && row.eff !== "skipped" && row.eff !== "not_found";
    return {
      key: row.key,
      track: row.track,
      eff: row.eff,
      r,
      s: hasMatch ? s : null,
      cands: distinct([r.best, ...r.alternatives].filter((x): x is YtmSong => !!x)),
    };
  });
</script>

{#snippet candList(list: YtmSong[], key: string, r: MatchResult, sel: string | null, empty: Key, album: boolean)}
  <ul class="cands">
    {#each list as c, n (c.videoId)}
      <li>
        <button class={["cand", { sel: sel === c.videoId }]} onclick={() => choose(key, r, c)}>
          {#if album}
            <span class="num">{n + 1}</span>
          {:else}
            <span class="radio"></span>
          {/if}
          <span class="cm">
            <span class="t1">{c.title}</span>
            <span class="t2">{c.artists.join(", ")}{#if album && c.album}{" · "}{c.album}{/if}</span>
          </span>
          <span class="use">{t("match.useThis")}</span>
          <span class="dim">{dur(c.durationMs)}</span>
        </button>
      </li>
    {:else}
      <li class="none-li">{t(empty)}</li>
    {/each}
  </ul>
{/snippet}

<svelte:window onkeydown={onPaneKey} />

<div class="mt">
  <!-- Status tiles; each one filters the table. The last carries the progress. -->
  <div class="tiles">
    <button class={["tile", { cur: filter === "matched" }]} aria-pressed={filter === "matched"} onclick={() => setFilter(filter === "matched" ? "all" : "matched")}>
      <span class="tl1"><span class="dot" style:background="var(--ok)"></span>{t("match.st.matched")}</span>
      <span class="big">{num(counts.matched + counts.chosen)}</span>
      <span class="tl3">{t("match.tile.byHand", { n: counts.chosen })}</span>
    </button>
    <button class={["tile", { cur: filter === "uncertain" }]} aria-pressed={filter === "uncertain"} onclick={() => setFilter(filter === "uncertain" ? "all" : "uncertain")}>
      <span class="tl1"><span class="dot" style:background="var(--warn)"></span>{t("match.st.uncertain")}</span>
      <span class="big">{num(counts.uncertain)}</span>
      <span class="tl3">{counts.uncertain ? t("match.tile.check") : "—"}</span>
    </button>
    <button class={["tile", { cur: filter === "not_found" }]} aria-pressed={filter === "not_found"} onclick={() => setFilter(filter === "not_found" ? "all" : "not_found")}>
      <span class="tl1"><span class="dot" style:background="var(--bad)"></span>{t("match.st.notFound")}</span>
      <span class="big">{num(counts.not_found + counts.skipped)}</span>
      <span class="tl3">{t("match.tile.skipped", { n: counts.skipped })}</span>
    </button>
    <div class="tile prog">
      <div class="ptop">
        <div class="pinfo">
          <span class="tl1"><span class="dot" style:background="var(--c1)"></span>{t("match.tile.progress")}</span>
          <span class="big">
            {app.matching ? pctFmt.format(progress) : pctFmt.format(pct / 100)}<span class="of">{num(app.matching ? app.matchDone : ready)} / {num(app.matching ? app.matchTotal : total)}</span>
          </span>
        </div>
        {#if app.matching}
          <button class="btn sm danger" onclick={cancel}><Icon name="stop" size={13} /> {t("common.cancel")}</button>
        {:else if counts.pending}
          <button class="btn sm" onclick={start} disabled={updater.status === "downloading"}><Icon name="refresh" size={13} /> {t("match.continue")}</button>
        {:else if app.failedTracks.length}
          <button class="btn sm" onclick={retryFailed} disabled={updater.status === "downloading"}><Icon name="refresh" size={13} /> {t("match.retryFailed")}</button>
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
        <div class="fill" style:transform="scaleX({app.matching ? progress : pct / 100})"></div>
      </div>
      <span class="tl3">
        {#if app.matching}
          {t("match.running", { done: app.matchDone, total: app.matchTotal })}
        {:else if counts.pending}
          {t("match.pending", { n: counts.pending })}
        {:else if app.failedTracks.length}
          {t("match.failedTitle", { n: app.failedTracks.length })}
        {:else}
          {t("match.doneSummary", { n: total })}
        {/if}
      </span>
      {#if app.matching}<span class="tl3">{etaText(eta.remaining)}</span>{/if}
    </div>
  </div>

  <div class="main">
    <!-- Table, grouped by status -->
    <section class="table" aria-label={t("match.tableLabel")}>
      <div class="thead">
        <span class="tcount">{t("common.songs", { n: visible.length })}</span>
        <div class="seg" role="tablist" aria-label={t("match.filterLabel")}>
          {#each TABS as tab (tab.id)}
            <button class={["sg", { on: filter === tab.id }]} role="tab" aria-selected={filter === tab.id} onclick={() => setFilter(tab.id)}>
              {t(tab.k)} <span class="cnt">{num(tab.n())}</span>
            </button>
          {/each}
        </div>
      </div>

      <div class="cols" role="presentation">
        <span class="c-idx">#</span>
        <span>{t("match.f.title")}</span>
        <span class="c-art">{t("match.f.artist")}</span>
        <span>{t("match.col.match")}</span>
        <span class="c-conf">{t("match.f.confidence")}</span>
        <span>{t("match.col.status")}</span>
        <span><span class="sr-only">{t("match.col.actions")}</span></span>
      </div>

      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="tbody" bind:this={tbody} onkeydown={onKey}>
        {#each grouped as g (g.id)}
          <div class="group" style:--gc={g.c}>
            <span class="gdot"></span>
            <span class="gname">{t(g.k)}</span>
            <span class="gbadge">{num(g.total)}</span>
            <span class="gline"></span>
          </div>
          {#each g.rows as row (row.key)}
            {const r = $derived(row.result)}
            {const s = $derived(r ? shown(row.key, r) : null)}
            {const m = $derived(s && row.eff !== "skipped" && row.eff !== "not_found" ? s : null)}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div class={["row", { cur: openKey === row.key }]} data-k={row.key} onclick={(e) => rowClick(e, row)}>
              <span class="c-idx">{row.i + 1}</span>
              <span class="c-txt">
                {#if r}
                  <button class="nm" title={row.track.title} onclick={() => toggle(row.key, r)}>{row.track.title}</button>
                {:else}
                  <span class="nm plain">{row.track.title}</span>
                {/if}
              </span>
              <span class="c-txt c-art sub">{row.track.artists.join(", ")}</span>
              <span class="c-txt">
                {#if !r}
                  <span class="shimmer"></span>
                {:else if m}
                  <span title="{m.title} · {m.artists.join(', ')}">{m.title}<span class="sub">{" · "}{m.artists.join(", ")}</span></span>
                {:else}
                  <span class="faint">—</span>
                {/if}
              </span>
              <span class="c-conf">
                {#if r && (row.eff === "matched" || row.eff === "uncertain")}
                  <span class="cv">{pctFmt.format(r.confidence)}</span>
                  {const lit = $derived(Math.round(r.confidence * 5))}
                  <span class={["cb", row.eff]} aria-hidden="true">
                    {#each { length: 5 } as _, b (b)}<span class={{ on: b < lit }}></span>{/each}
                  </span>
                {/if}
              </span>
              <span class="c-st">
                <span class="pill {PILL[row.eff].cls}">{t(PILL[row.eff].k)}</span>
                {#if r?.cached}<span class="cached" title={t("match.cachedHint")}><span class="sr-only">{t("match.cached")}</span></span>{/if}
              </span>
              <span class="c-act">
                {#if r && row.eff === "uncertain" && m}
                  <button class="btn sm ghost qa ok" title={t("match.quickOk")} aria-label={t("match.quickOk")} disabled={app.matching} onclick={(e) => { e.stopPropagation(); choose(row.key, r, m); }}>
                    <Icon name="check" size={14} />
                  </button>
                  <button class="btn sm ghost qa" title={t("match.quickSkip")} aria-label={t("match.quickSkip")} disabled={app.matching} onclick={(e) => { e.stopPropagation(); choose(row.key, r, null); }}>
                    <Icon name="skip" size={14} />
                  </button>
                {/if}
                {#if r}
                  <button class="btn sm ghost" onclick={() => toggle(row.key, r)} aria-expanded={openKey === row.key}>
                    {openKey === row.key
                      ? t("common.close")
                      : row.eff === "uncertain" || row.eff === "not_found"
                        ? t("match.review")
                        : t("match.change")}
                  </button>
                {/if}
              </span>
            </div>
          {/each}
        {:else}
          <div class="empty">
            <Icon name="search" size={20} />
            <p>{t("match.emptyFilter")}</p>
          </div>
        {/each}
        {#if visible.length > limit}
          <div class="morebar">
            <button class="btn sm" onclick={() => (limit += 300)}>{t("match.showMore", { n: visible.length - limit })}</button>
          </div>
        {/if}
      </div>
    </section>

    <!-- Detail pane: the review of the row in focus -->
    <aside class="detail" aria-live="polite">
      {#key openKey}
        <div class="dwrap" in:fade={{ duration: mdur(120) }}>
          {#if !cur}
            <div class="tips">
              <div class="tiph"><Icon name="info" size={15} /> {t("match.tips")}</div>
              <p><Icon name="arrowRight" size={13} /> {t("match.tip1")}</p>
              <p><Icon name="alert" size={13} /> {t("match.tip2")}</p>
              <p><Icon name="skip" size={13} /> {t("match.tip3")}</p>
            </div>
            <div class="dsum">
              <div class="drow"><span>{t("match.st.matched")}</span><span>{num(counts.matched)}</span></div>
              <div class="drow"><span>{t("match.st.chosen")}</span><span>{num(counts.chosen)}</span></div>
              <div class="drow"><span>{t("match.st.uncertain")}</span><span>{num(counts.uncertain)}</span></div>
              <div class="drow"><span>{t("match.st.notFound")}</span><span>{num(counts.not_found)}</span></div>
              <div class="drow"><span>{t("match.st.skipped")}</span><span>{num(counts.skipped)}</span></div>
              <div class="drow"><span>{t("match.st.pending")}</span><span>{num(counts.pending)}</span></div>
            </div>
          {:else}
            <header class="dh">
              <span class="art"><Icon name="music" size={20} /></span>
              <div class="dt">
                <h2>{cur.track.title}</h2>
                <p>{cur.track.artists.join(", ")}</p>
              </div>
              <button class="tb" onclick={() => (openKey = null)} aria-label={t("common.close")} title={t("common.close")}>
                <Icon name="x" size={15} />
              </button>
            </header>

            <div class="stl">
              <span class="pill {PILL[cur.eff].cls}">{t(PILL[cur.eff].k)}</span>
              {#if cur.r.cached}<span class="pill info" title={t("match.cachedHint")}>{t("match.cached")}</span>{/if}
            </div>

            <div class="mini">
              <div class="mtl">
                <span class="ml">{t("match.f.confidence")}</span>
                <span class="mv">{cur.eff === "matched" || cur.eff === "uncertain" ? pctFmt.format(cur.r.confidence) : "—"}</span>
              </div>
              <div class="mtl">
                <span class="ml">{t("match.f.durDiff")}</span>
                <span class="mv">{cur.s ? durDiff(cur.track.durationMs, cur.s.durationMs) : "—"}</span>
              </div>
            </div>

            <!-- Spotify against what YouTube Music offers -->
            <div class="cmp" role="table" aria-label={t("match.compareLabel")}>
              <div class="cr ch" role="row">
                <span role="columnheader"><span class="sr-only">{t("match.f.field")}</span></span>
                <span role="columnheader">{t("match.col.source")}</span>
                <span role="columnheader">{t("match.col.match")}</span>
              </div>
              <div class="cr" role="row">
                <span role="rowheader">{t("match.f.title")}</span>
                <span role="cell">{cur.track.title}</span>
                <span role="cell">{cur.s?.title ?? "—"}</span>
              </div>
              <div class="cr" role="row">
                <span role="rowheader">{t("match.f.artist")}</span>
                <span role="cell">{cur.track.artists.join(", ")}</span>
                <span role="cell">{cur.s ? cur.s.artists.join(", ") : "—"}</span>
              </div>
              <div class="cr" role="row">
                <span role="rowheader">{t("match.f.album")}</span>
                <span role="cell">{cur.track.album ?? "—"}</span>
                <span role="cell">{cur.s?.album ?? "—"}</span>
              </div>
              <div class="cr" role="row">
                <span role="rowheader">{t("match.f.duration")}</span>
                <span role="cell" class="tnum">{dur(cur.track.durationMs) || "—"}</span>
                <span role="cell" class="tnum">{dur(cur.s?.durationMs) || "—"}</span>
              </div>
            </div>

            <!-- Review actions wait while a match job runs. -->
            <fieldset class="fs" disabled={app.matching}>
              {#if cur.s}
                {#if cur.key in app.decisions}
                  <div class="okrow"><span class="pill ok"><Icon name="check" size={13} /> {t("match.confirmed")}</span></div>
                {:else}
                  {const c = $derived(cur)}
                  <button class="btn primary confirm" onclick={() => c.s && choose(c.key, c.r, c.s)}>
                    <Icon name="check" size={15} /> {t("match.confirm")}
                  </button>
                {/if}
              {/if}
              <div class="keys">
                <span class="kbd">Enter</span> {t("match.keyOk")} · <span class="kbd">1–9</span> {t("match.keyPick")} · <span class="kbd">S</span> {t("match.keySkip")}
              </div>

              <div class="sec">
                <h3 class="sh">{t("match.candidates")} <span class="cnt">{num(cur.cands.length)}</span></h3>
                {@render candList(cur.cands, cur.key, cur.r, cur.s?.videoId ?? null, "match.noCandidates", true)}
              </div>

              <div class="sec">
                <h3 class="sh">{t("match.customSearch")}</h3>
                <form class="sform" onsubmit={runSearch}>
                  <input class="input" bind:value={searchQ} aria-label={t("match.customSearch")} />
                  <button class="btn" type="submit" disabled={searching}>
                    {#if searching}<span class="spinner"></span>{:else}<Icon name="search" size={15} />{/if}
                    {t("common.search")}
                  </button>
                </form>
                {#if searchRes}
                  {@render candList(searchRes, cur.key, cur.r, cur.s?.videoId ?? null, "match.noResults", false)}
                {/if}
              </div>

              <div class="dfoot">
                {#if cur.key in app.decisions}
                  {const c = $derived(cur)}
                  <button class="btn sm ghost" onclick={() => reset(c.key, c.r)}><Icon name="refresh" size={14} /> {t("match.resetChoice")}</button>
                {/if}
                <div class="spacer"></div>
                {#if cur.eff !== "skipped"}
                  {const c = $derived(cur)}
                  <button class="btn sm" onclick={() => choose(c.key, c.r, null)}><Icon name="skip" size={14} /> {t("match.skip")}</button>
                {/if}
              </div>
            </fieldset>
          {/if}
        </div>
      {/key}
    </aside>
  </div>
</div>

<style>
  .mt {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: var(--s3);
    height: 100%;
  }
  .spacer {
    flex: 1;
  }

  /* --- tiles --- */
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr)) minmax(0, 1.4fr);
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
    min-width: 0;
    padding: var(--s3) var(--s4);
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
  button.tile:hover {
    background: var(--hover);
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
    white-space: nowrap;
  }
  .of {
    margin-left: 8px;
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
    font-variant-numeric: tabular-nums;
  }
  .ptop {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s3);
  }
  .pinfo {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  /* Fluent progress bar: a 3px track, the accent fill. */
  .bar {
    height: 3px;
    margin: 4px 0;
    border-radius: 99px;
    background: var(--line);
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

  /* --- main: table + detail --- */
  .main {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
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
    --cols: 40px minmax(0, 1.25fr) minmax(0, 0.85fr) minmax(0, 1.5fr) 92px 124px 140px;
  }
  .thead {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s4);
    padding: var(--s3) var(--s3) var(--s2) var(--s4);
  }
  .tcount {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .seg {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--bg-2);
    min-width: 0;
    overflow-x: auto;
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
  .sg:hover {
    color: var(--text);
  }
  .sg.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--line), var(--shadow-xs);
  }
  .cnt {
    font-size: var(--fs-xs);
    color: var(--faint);
    font-variant-numeric: tabular-nums;
    font-weight: 400;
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
  .c-idx {
    text-align: right;
    color: var(--faint);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .cols .c-idx {
    font-size: var(--fs-sm);
  }
  .c-txt {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .sub {
    color: var(--muted);
  }
  .c-conf {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }
  .cv {
    width: 36px;
    font-size: var(--fs-sm);
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  /* Equalizer-style meter: five rising bars, lit by confidence (one per
     20 %), in the row's status colour. Fixed 24×14 box. */
  .cb {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 14px;
    flex: none;
  }
  .cb span {
    width: 3px;
    border-radius: 1px;
    background: var(--line-2);
    transition: background-color var(--t) var(--ease-soft);
  }
  .cb span:nth-child(1) {
    height: 36%;
  }
  .cb span:nth-child(2) {
    height: 52%;
  }
  .cb span:nth-child(3) {
    height: 68%;
  }
  .cb span:nth-child(4) {
    height: 84%;
  }
  .cb span:nth-child(5) {
    height: 100%;
  }
  .cb.matched .on {
    background: var(--ok);
  }
  .cb.uncertain .on {
    background: var(--warn);
  }
  .c-st {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .cached {
    width: 6px;
    height: 6px;
    flex: none;
    border-radius: 50%;
    background: var(--info);
  }
  .c-act {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
  }
  .c-act .btn:not(.qa) {
    min-width: 72px;
  }
  .c-act .qa {
    width: 28px;
    min-width: 0;
    padding: 0;
    justify-content: center;
  }
  .c-act .qa.ok {
    color: var(--ok);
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
    background: color-mix(in srgb, var(--gc) 7%, var(--surface));
    position: sticky;
    top: 0;
    z-index: 1;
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
  .nm {
    max-width: 100%;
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
    vertical-align: middle;
  }
  .nm.plain {
    cursor: default;
    color: var(--muted);
  }
  button.nm:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
    text-decoration-color: var(--line-3);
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
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s2);
    padding: var(--s8);
    color: var(--muted);
  }
  .morebar {
    padding: var(--s3);
    display: flex;
    justify-content: center;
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
  .art {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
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
  .stl {
    display: flex;
    gap: var(--s2);
    flex-wrap: wrap;
    margin-top: calc(var(--s2) * -1);
  }

  .mini {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s2);
  }
  .mtl {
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

  .cmp {
    display: flex;
    flex-direction: column;
    font-size: var(--fs-sm);
  }
  .cr {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--s3);
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }
  .cr.ch {
    border-top: 0;
    padding-top: 0;
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .cr > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .cr [role="rowheader"] {
    color: var(--muted);
  }

  .fs {
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .sec {
    border-top: 1px solid var(--line);
    padding-top: var(--s3);
  }
  .sh {
    display: flex;
    align-items: baseline;
    gap: var(--s2);
    margin-bottom: var(--s2);
    font-family: var(--font);
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-2);
  }
  .cands {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  .cands li + li {
    border-top: 1px solid var(--line);
  }
  .sform + .cands {
    margin-top: var(--s2);
  }
  .none-li {
    padding: var(--s2) 0;
    font-size: var(--fs-sm);
    color: var(--faint);
  }
  .cand {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 7px var(--s2);
    border: 0;
    border-radius: var(--r);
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
  .cand:active:not(:disabled) {
    transform: scale(0.99);
    transition-duration: 60ms;
  }
  .cand:hover:not(:disabled) {
    background: var(--hover);
  }
  .cand:disabled {
    cursor: not-allowed;
    opacity: 0.6;
  }
  .cand.sel {
    background: var(--row-sel);
  }
  .cand:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .num {
    flex: none;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: var(--bg-2);
    color: var(--text-2);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .cand.sel .num {
    background: var(--accent);
    color: var(--on-accent, var(--bg));
  }
  .use {
    flex: none;
    font-size: var(--fs-xs);
    color: var(--muted);
    opacity: 0;
    transition: opacity var(--t-fast) var(--ease-soft);
  }
  .cand:hover:not(:disabled) .use,
  .cand:focus-visible .use {
    opacity: 1;
  }
  .confirm {
    width: 100%;
    justify-content: center;
  }
  .okrow {
    display: flex;
  }
  .keys {
    font-size: var(--fs-xs);
    color: var(--muted);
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
  .t1,
  .t2 {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t1 {
    font-size: var(--fs-sm);
  }
  .t2 {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .dim {
    color: var(--faint);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .sform {
    display: flex;
    gap: var(--s2);
  }
  .dfoot {
    display: flex;
    align-items: center;
    gap: var(--s2);
    border-top: 1px solid var(--line);
    padding-top: var(--s3);
  }

  @media (max-width: 1180px) {
    .table {
      --cols: 40px minmax(0, 1.2fr) 0 minmax(0, 1.4fr) 92px 120px 140px;
    }
    .c-art {
      visibility: hidden;
    }
    .main {
      grid-template-columns: minmax(0, 1fr) 320px;
    }
  }
  @media (max-width: 960px) {
    .table {
      --cols: 40px minmax(0, 1fr) 0 minmax(0, 1fr) 0 120px 140px;
    }
    .c-conf {
      visibility: hidden;
    }
    .tiles {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .tile.prog {
      grid-column: 1 / -1;
      border-left: 0;
      border-top: 1px solid var(--line);
    }
  }
  @media (max-width: 820px) {
    .main {
      grid-template-columns: minmax(0, 1fr);
    }
    .detail {
      display: none;
    }
  }
</style>
