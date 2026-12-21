<script lang="ts">
  // Transfer step, Argus layout: tiles (the plan, then the result), one table
  // of the plan's items (options, then live progress, then the outcome), and
  // a side pane (tips, then overall progress, then the missing report).
  import { fly, fade } from "svelte/transition";
  import { untrack } from "svelte";
  import { dur, stagger, easeOut, T, motion } from "$lib/motion.svelte";
  import { Eta, etaText } from "$lib/eta.svelte";
  import { app, errMessage, sentKeys, type SameName } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { updater } from "$lib/updater.svelte";
  import { t, num, i18n, type Key } from "$lib/i18n/index.svelte";
  import type { MissingRow, PlanItem, Privacy, TransferPlan } from "$lib/types";
  import Icon from "./Icon.svelte";
  import Num from "./Num.svelte";
  import SameNameDialog from "./SameNameDialog.svelte";
  import TransferStage from "./TransferStage.svelte";

  const plan = $derived(app.runPlan && (app.transferring || app.report) ? app.runPlan : app.buildPlan());
  const totalSongs = $derived(plan.items.reduce((n, i) => n + sentKeys(i).length, 0));
  const missing: MissingRow[] = $derived(app.report ? app.missingRows() : []);

  const ICON = { liked: "heart", playlist: "list", albums: "disc" } as const;
  const MSG: Record<string, Key> = {
    creating: "xfer.msg.creating",
    checking: "xfer.msg.checking",
    adding: "xfer.msg.adding",
    liking: "xfer.msg.liking",
    saving: "xfer.msg.saving",
  };

  const PRIV: Record<Privacy, Key> = {
    PRIVATE: "privacy.private",
    UNLISTED: "privacy.unlisted",
    PUBLIC: "privacy.public",
  };

  // Transfer stage: shown while a job runs, and for a short settle after a
  // finished (not cancelled, not failed) run.
  let stageFinal = $state<number | null>(null);
  let settleTimer: ReturnType<typeof setTimeout> | null = null;
  function endSettle() {
    if (settleTimer) clearTimeout(settleTimer);
    settleTimer = null;
    stageFinal = null;
  }
  let gone = false;
  $effect(() => () => {
    gone = true;
    if (settleTimer) clearTimeout(settleTimer);
  });
  const showStage = $derived(app.transferring || stageFinal !== null);

  /** The question before a transfer: same-named lists, or a check that failed. */
  let ask = $state<{ plan: TransferPlan; rows: SameName[]; error: string } | null>(null);

  async function start() {
    const p = app.buildPlan();
    if (!p.items.length || app.transferring || app.preparing) return;
    if (!app.makesPlaylists(p)) return run(p);
    app.preparing = true;
    try {
      const rows = app.sameNames(p, await api.ytmOwnPlaylists());
      if (gone) return;
      if (rows.length) ask = { plan: p, rows, error: "" };
      else void run(p);
    } catch (e) {
      // Never go on silently: this check is what keeps lists from doubling.
      if (!gone) ask = { plan: p, rows: [], error: errMessage(e) };
    } finally {
      app.preparing = false;
    }
  }

  function answer(rows: SameName[]) {
    if (!ask) return;
    const by = new Map(rows.map((r) => [r.index, r]));
    const items = ask.plan.items.flatMap((it, i) => {
      const r = by.get(i);
      if (!r || r.choice === "new") return [it];
      return r.choice === "add" ? [{ ...it, targetId: r.existing.id }] : [];
    });
    ask = null;
    if (items.length) void run({ items });
    else app.toast("info", t("same.nothing"));
  }

  async function run(p: TransferPlan) {
    // An update install closes the app; never start a job under it.
    if (!p.items.length || app.transferring || updater.status === "downloading") return;
    const jobId = api.newJobId();
    app.runPlan = p;
    app.transferJobId = jobId;
    app.transferProgress = {};
    app.report = null;
    endSettle();
    const un = await api.onTransferProgress((e) => {
      if (e.jobId !== jobId) return;
      app.transferProgress[e.index] = { done: e.done, total: e.total, message: e.message };
    });
    try {
      const rep = await api.runTransfer(jobId, p);
      app.setReport(rep);
      const added = rep.items.reduce((n, i) => n + i.added, 0);
      const problem = rep.items.find((i) => i.error);
      if (rep.cancelled) app.toast("info", t("xfer.cancelledToast"), t("xfer.addedSoFar", { n: added }));
      else if (problem) app.toast("error", t("xfer.problemTitle"), problem.error ?? "", 9000);
      else {
        app.toast("success", t("xfer.doneToast"), t("xfer.addedSoFar", { n: added }));
        // The stage stays a moment to land the last songs, then folds away.
        stageFinal = added;
        settleTimer = setTimeout(endSettle, motion.reduced ? 1400 : 2600);
      }
    } catch (e) {
      app.error(e, t("xfer.error"));
    } finally {
      un();
      app.transferJobId = null;
    }
  }

  // The primary action lives in the footer (+page.svelte); offer it while
  // the plan is on screen and has something to move.
  $effect(() => {
    if (app.report || app.transferring || !plan.items.length || updater.status === "downloading") return;
    app.startTransfer = start;
    return () => {
      if (app.startTransfer === start) app.startTransfer = null;
    };
  });

  async function cancel() {
    if (!app.transferJobId) return;
    try {
      await api.cancelJob(app.transferJobId);
    } catch (e) {
      app.error(e);
    }
  }

  const stamp = () => new Date().toISOString().slice(0, 10);

  async function saveCsv() {
    if (!app.report) return;
    try {
      const path = await api.saveReportCsv(app.report, t("xfer.saveTitle"), `playmover-${stamp()}.csv`);
      if (!path) return;
      app.toast("success", t("xfer.saved"), path);
    } catch (e) {
      app.error(e, t("xfer.saveError"));
    }
  }

  async function saveMissing() {
    try {
      const path = await api.saveMissingReport(missing, t("xfer.missingSaveTitle"), `playmover-${t("xfer.missingFile")}-${stamp()}.html`);
      if (!path) return;
      app.toast("success", t("xfer.saved"), path);
    } catch (e) {
      app.error(e, t("xfer.saveError"));
    }
  }

  function ytSearch(m: MissingRow) {
    const q = `${m.artists.join(" ")} ${m.title}`.trim();
    api.openExternal(`https://music.youtube.com/search?q=${encodeURIComponent(q)}`);
  }

  const totals = $derived.by(() => {
    const r = app.report;
    if (!r) return { added: 0, failed: 0 };
    return r.items.reduce((a, i) => ({ added: a.added + i.added, failed: a.failed + i.failed }), { added: 0, failed: 0 });
  });

  // --- tiles and progress ---------------------------------------------------
  /** The run ended, but an item stopped with an error. */
  const hasProblem = $derived(!!app.report?.items.some((i) => i.error));
  const outcome = $derived(app.report?.cancelled ? t("xfer.cancelledTitle") : hasProblem ? t("xfer.problemTitle") : t("xfer.doneTitle"));
  const phase = $derived(app.report ? "done" : app.transferring ? "run" : "plan");
  const listItems = $derived(plan.items.filter((i) => i.kind === "playlist").length);
  const likedItem = $derived(plan.items.find((i) => i.kind === "liked"));
  const albumsItem = $derived(plan.items.find((i) => i.kind === "albums"));

  /** Work in one item: songs, or albums for the album item. */
  const size = (it: PlanItem) => (it.kind === "albums" ? (it.albums?.length ?? 0) : sentKeys(it).length);
  const overall = $derived.by(() => {
    let done = 0;
    let all = 0;
    for (const [i, it] of plan.items.entries()) {
      const p = app.transferProgress[i];
      // Total 0 is real: nothing new to add to this list.
      all += p ? p.total : size(it);
      done += p ? p.done : 0;
    }
    return { done, all, frac: all ? Math.min(1, done / all) : 0 };
  });
  const current = $derived.by(() => {
    // Items run in order, so the last one heard of is the running one; an
    // earlier unfinished one stopped with an error.
    for (let i = plan.items.length - 1; i >= 0; i--) {
      const p = app.transferProgress[i];
      if (p) return p.done < p.total ? { it: plan.items[i], i, p } : null;
    }
    return null;
  });
  // The percent sign goes before the number in some locales (Turkish: %5).
  const pctFirst = $derived.by(() => {
    const parts = new Intl.NumberFormat(i18n.tag, { style: "percent" }).formatToParts(0.5);
    return parts.findIndex((x) => x.type === "percentSign") < parts.findIndex((x) => x.type === "integer");
  });
  const pctNum = $derived(Math.round(overall.frac * 100));

  // Time left, from the same processed/total the pane shows.
  const eta = new Eta();
  $effect(() => {
    if (app.transferring) eta.push(overall.done, overall.all);
    else untrack(() => eta.reset());
  });

  // Items that finished during this run, newest first.
  let finished = $state<number[]>([]);
  $effect(() => {
    if (!app.transferring) {
      untrack(() => (finished = []));
      return;
    }
    const ended = plan.items.flatMap((_, i) => {
      const p = app.transferProgress[i];
      return p && p.done >= p.total ? [i] : [];
    });
    untrack(() => {
      const fresh = ended.filter((n) => !finished.includes(n));
      if (fresh.length) finished = [...fresh.reverse(), ...finished];
    });
  });
  const recent = $derived(finished.slice(0, 4));

  const skippedN = $derived(missing.filter((m) => m.reason === "skipped").length);
  const missingN = $derived(missing.length - skippedN);

  function target(it: { kind: PlanItem["kind"]; privacy?: Privacy }) {
    if (it.kind === "liked") return t("xfer.target.likes");
    if (it.kind === "albums") return t("albums.toLibrary");
    return it.privacy ? t(PRIV[it.privacy]) : "YouTube Music";
  }
</script>

{#if ask}
  <SameNameDialog rows={ask.rows} error={ask.error} ongo={answer} oncancel={() => (ask = null)} />
{/if}

<div class="xf">
  <!-- Tiles: the plan before and during the run, the outcome after -->
  {#key phase === "done"}
    <div class="tiles" in:fade={{ duration: dur(120) }}>
      {#if app.report}
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--ok)"></span>{t("xfer.tile.added")}</span>
          <span class="big"><Num value={totals.added} /></span>
          <span class="tl3">{t("xfer.tile.addedSub", { n: app.report.items.length })}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--faint)"></span>{t("match.st.skipped")}</span>
          <span class="big"><Num value={skippedN} /></span>
          <span class="tl3">{t("xfer.tile.skippedSub")}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--bad)"></span>{t("xfer.tile.missing")}</span>
          <span class="big"><Num value={missingN} /></span>
          <span class="tl3">{totals.failed ? t("xfer.failedCount", { n: totals.failed }) : t("xfer.tile.missingSub")}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background={app.report.cancelled || hasProblem ? "var(--warn)" : "var(--c1)"}></span>{t("xfer.col.status")}</span>
          <span class="big sm">{outcome}</span>
          <span class="tl3">{t("xfer.doneBody", { added: totals.added, lists: app.report.items.length })}</span>
        </div>
      {:else}
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c2)"></span>{t("sel.playlists")}</span>
          <span class="big">{num(listItems)}</span>
          <span class="tl3">{t("xfer.tile.listsSub")}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c4)"></span>{t("xfer.tile.songs")}</span>
          <span class="big">
            {#if app.transferring}<Num value={overall.done} /><span class="of">/ {num(overall.all)}</span>{:else}{num(totalSongs)}{/if}
          </span>
          <span class="tl3">{app.transferring ? etaText(eta.remaining) : t("xfer.tile.songsSub")}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c1)"></span>{t("liked.name")}</span>
          <span class="big">{num(likedItem ? size(likedItem) : 0)}</span>
          <span class="tl3">{likedItem ? t("xfer.target.likes") : "—"}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c3)"></span>{t("albums.name")}</span>
          <span class="big">{num(albumsItem?.albums?.length ?? 0)}</span>
          <span class="tl3">{albumsItem ? t("albums.toLibrary") : "—"}</span>
        </div>
      {/if}
    </div>
  {/key}

  <div class="main">
    <!-- Items -->
    <section class="table" aria-label={t("xfer.planTitle")}>
      <div class="thead">
        <span class="tcount">
          {#if app.report}{t("xfer.resultTitle")}{:else if app.transferring}{t("xfer.running")}{:else}{t("xfer.planTitle")}{/if}
        </span>
        <span class="tq">
          {#if app.report}{t("xfer.items", { n: app.report.items.length })}{:else}{t("xfer.planBody", { lists: plan.items.length, songs: totalSongs })}{/if}
        </span>
        <div class="spacer"></div>
        {#if app.report}
          <button class="btn sm" onclick={saveCsv}><Icon name="download" size={14} /> {t("xfer.saveCsv")}</button>
        {:else if app.transferring}
          <button class="btn sm danger" onclick={cancel}><Icon name="stop" size={13} /> {t("common.cancel")}</button>
        {/if}
      </div>

      {#if showStage}
        <TransferStage
          items={plan.items}
          done={overall.done}
          all={overall.all}
          final={stageFinal}
          curName={current?.it.name ?? null}
          curKind={current?.it.kind ?? null}
          curStatus={current ? (MSG[current.p.message] ? t(MSG[current.p.message]) : current.p.message) : t("xfer.queued")}
          pct={pctNum}
          {pctFirst}
          etaLine={etaText(eta.remaining)}
        />
      {/if}

      <div class="cols" role="presentation">
        <span></span>
        <span>{t("xfer.col.name")}</span>
        <span class="c-tg">{t("xfer.col.target")}</span>
        <span class="c-num">{t("xfer.col.songs")}</span>
        <span>{t("xfer.col.status")}</span>
        <span>{app.report ? t("xfer.col.result") : app.transferring ? t("xfer.col.progress") : t("xfer.col.option")}</span>
        <span><span class="sr-only">{t("match.col.actions")}</span></span>
      </div>

      <div class="tbody">
        {#if app.report}
          {#each app.report.items as it, i (i)}
            {const st = $derived(it.error ? "bad" : it.failed ? "warn" : "ok")}
            <div class="row">
              <span class={["ic", { liked: it.kind === "liked" }]}><Icon name={ICON[it.kind]} size={14} /></span>
              <span class="c-txt nm" title={it.name}>{it.name}</span>
              <span class="c-txt c-tg sub">{target({ kind: it.kind, privacy: plan.items[i]?.privacy })}</span>
              <span class="c-num">{num(it.added + it.failed)}</span>
              <span><span class="pill {st}" title={it.error ?? undefined}>{it.error ? t("xfer.st.error") : it.failed ? t("xfer.st.partial") : t("xfer.st.done")}</span></span>
              <span class="c-txt">
                {#if it.error}
                  <span class="err" title={it.error}>{it.error}</span>
                {:else}
                  <span class="okc">{it.kind === "albums" ? t("albums.saved", { n: it.added }) : t("xfer.added", { n: it.added })}</span>
                  {#if it.failed}<span class="badc">{" · "}{it.kind === "albums" ? t("albums.notFound", { n: it.failed }) : t("xfer.failed", { n: it.failed })}</span>{/if}
                {/if}
              </span>
              <span class="c-act">
                {#if it.playlistId}
                  <button
                    class="btn sm ghost icon-only"
                    aria-label={t("xfer.open")}
                    title={t("xfer.open")}
                    onclick={() => api.openExternal(`https://music.youtube.com/playlist?list=${it.playlistId}`)}
                  >
                    <Icon name="external" size={14} />
                  </button>
                {/if}
              </span>
            </div>
          {/each}
        {:else}
          {#each plan.items as it, i (i)}
            {const p = $derived(app.transferProgress[i])}
            {const fin = $derived(!!p && p.done >= p.total)}
            {const frac = $derived(fin ? 1 : p ? p.done / p.total : 0)}
            {const sync = $derived(it.sourceId ? app.sync[it.sourceId] : undefined)}
            <div class={["row", { cur: app.transferring && current?.i === i }]} in:fly={{ y: 6, duration: dur(220), delay: stagger(Math.min(i, 16)), easing: easeOut }}>
              <span class={["ic", { liked: it.kind === "liked" }]}><Icon name={ICON[it.kind]} size={14} /></span>
              <span class="c-txt nm" title={it.name}>{it.name}</span>
              <span class="c-txt c-tg sub">{target(it)}</span>
              <span class="c-num">{it.kind === "albums" ? t("albums.count", { n: size(it) }) : num(size(it))}</span>
              <span class="c-txt">
                {#if app.transferring}
                  {#if fin}
                    <span class="pill ok">{t("xfer.st.done")}</span>
                  {:else if p}
                    <span class="pill info">{MSG[p.message] ? t(MSG[p.message]) : p.message}</span>
                  {:else}
                    <span class="pill neutral">{t("xfer.queued")}</span>
                  {/if}
                {:else if sync?.previouslyTransferred}
                  {#if sync.newTracks}
                    <span class="pill ok" title={t("sel.prevHint")}>{t("sel.newTracks", { n: sync.newTracks })}</span>
                  {:else}
                    <span class="pill info" title={t("sel.prevHint")}>{t("sel.prev")}</span>
                  {/if}
                {:else}
                  <span class="pill neutral">{t("xfer.st.ready")}</span>
                {/if}
              </span>
              <span class="c-prog">
                {#if app.transferring}
                  <span class="bar" role="progressbar" aria-label={it.name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(frac * 100)}>
                    <span class={["fill", { ok: fin, run: !fin && current?.i === i }]} style:width="{frac * 100}%"></span>
                  </span>
                  <span class="pc">{p ? `${num(p.done)}/${num(p.total)}` : ""}</span>
                {:else if sync?.previouslyTransferred && it.sourceId}
                  {const sid = $derived(it.sourceId)}
                  <label class="toggle">
                    <input type="checkbox" checked={app.isOnlyNew(sid)} onchange={(e) => (app.onlyNew[sid] = e.currentTarget.checked)} />
                    <span class="sw" aria-hidden="true"></span>
                    <span>{t("xfer.onlyNew")}</span>
                  </label>
                {:else}
                  <span class="faint">—</span>
                {/if}
              </span>
              <span></span>
            </div>
          {:else}
            <div class="empty">
              <Icon name="list" size={20} />
              <p>{t("xfer.nothing")}</p>
            </div>
          {/each}
        {/if}
      </div>
    </section>

    <!-- Side pane -->
    <aside class="detail" aria-live="polite">
      {#key phase}
        <div class="dwrap" in:fade={{ duration: dur(120) }}>
          {#if app.report}
            <header class="dh">
              <span class={["seal", { warn: app.report.cancelled || hasProblem }]}>
                <Icon name={app.report.cancelled || hasProblem ? "alert" : "check"} size={18} stroke={2.4} />
              </span>
              <div class="dt">
                <h2>{outcome}</h2>
                <p>
                  {t("xfer.doneBody", { added: totals.added, lists: app.report.items.length })}
                  {#if totals.failed}<button class="badlink" onclick={() => document.getElementById("missing")?.scrollIntoView({ behavior: "smooth", block: "start" })}>{t("xfer.failedCount", { n: totals.failed })}</button>{/if}
                </p>
              </div>
            </header>

            <section class="miss" id="missing">
              <div class="mh">
                <h3>{t("xfer.missingTitle")}</h3>
                {#if missing.length}<span class="gbadge">{num(missing.length)}</span>{/if}
              </div>
              <p class="mb">{missing.length ? t("xfer.missingBody", { n: missing.length }) : t("xfer.missingNone")}</p>
              {#if missing.length}
                <div class="acts">
                  <button class="btn sm" onclick={saveMissing}><Icon name="download" size={14} /> {t("xfer.missingSave")}</button>
                  <button class="btn sm ghost" onclick={saveCsv}><Icon name="download" size={14} /> {t("xfer.saveCsv")}</button>
                </div>
                <ul class="mlist">
                  {#each missing as m, i (i)}
                    <li>
                      <span class={["mdot", m.reason === "skipped" ? "sk" : "nf"]} title={m.reason === "skipped" ? t("match.st.skipped") : t("match.st.notFound")}></span>
                      <span class="mm">
                        <span class="m1">{m.title}</span>
                        <span class="m2">{m.reason === "skipped" ? t("match.st.skipped") : t("match.st.notFound")} · {m.artists.join(", ")}{#if m.playlist}{" · "}{m.playlist}{/if}</span>
                      </span>
                      <button class="btn sm ghost icon-only" onclick={() => ytSearch(m)} aria-label="{t('xfer.searchYt')}: {m.title}" title={t("xfer.searchYt")}>
                        <Icon name="search" size={14} />
                      </button>
                    </li>
                  {/each}
                </ul>
              {/if}
            </section>
          {:else if app.transferring}
            <header class="dh">
              <span class="art"><Icon name="refresh" size={20} /></span>
              <div class="dt">
                <h2><span class="live" aria-hidden="true"></span>{t("xfer.running")}</h2>
                <p>{t("xfer.keepOpen")}</p>
              </div>
            </header>
            <div class="ov">
              <span class="ovb">{#if pctFirst}%{/if}<Num value={pctNum} />{#if !pctFirst}%{/if}</span>
              <span class="bar wide" role="progressbar" aria-label={t("xfer.progressLabel")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pctNum}>
                <span class={["fill", { run: overall.frac < 1 }]} style:width="{overall.frac * 100}%"></span>
              </span>
              <span class="ovs"><Num value={overall.done} /> {t("xfer.processedTail", { total: overall.all })}</span>
              <span class="ovs eta">{etaText(eta.remaining)}</span>
            </div>
            <dl class="props">
              <dt>{t("xfer.p.current")}</dt>
              <dd class="cur">
                {#key current?.i}
                  <span class="curin" in:fly={{ y: 8, duration: dur(T.slow), easing: easeOut }}>{current ? current.it.name : "—"}</span>
                {/key}
              </dd>
              <dt>{t("xfer.col.status")}</dt>
              <dd>{current ? (MSG[current.p.message] ? t(MSG[current.p.message]) : current.p.message) : t("xfer.queued")}</dd>
              <dt>{t("xfer.p.account")}</dt>
              <dd>{app.ytm?.name ?? app.ytm?.handle ?? "—"}</dd>
            </dl>
            <div class="recent" aria-label={t("xfer.recent")}>
              <span class="rh">{t("xfer.recent")}</span>
              <ul>
                {#each recent as at (at)}
                  {const name = $derived(plan.items[at]?.name ?? "")}
                  <li in:fly={{ y: -10, duration: dur(T.slow), easing: easeOut }}>
                    <Icon name="check" size={13} stroke={2.4} />
                    <span class="rn" title={name}>{name}</span>
                  </li>
                {/each}
              </ul>
            </div>
            <button class="btn danger full" onclick={cancel}><Icon name="stop" size={14} /> {t("common.cancel")}</button>
          {:else}
            <header class="dh">
              <span class="art"><Icon name="list" size={20} /></span>
              <div class="dt">
                <h2>{t("xfer.planTitle")}</h2>
                <p>{t("xfer.planBody", { lists: plan.items.length, songs: totalSongs })}</p>
              </div>
            </header>
            <dl class="props">
              <dt>{t("xfer.p.account")}</dt>
              <dd>{app.ytm?.name ?? app.ytm?.handle ?? "—"}</dd>
              <dt>{t("xfer.p.items")}</dt>
              <dd>{num(plan.items.length)}</dd>
              <dt>{t("xfer.tile.songs")}</dt>
              <dd>{num(totalSongs)}</dd>
            </dl>
            <div class="tips">
              <div class="tiph"><Icon name="info" size={15} /> {t("xfer.tips")}</div>
              <p><Icon name="arrowRight" size={13} /> {t("xfer.tip1")}</p>
              <p><Icon name="refresh" size={13} /> {t("xfer.tip2")}</p>
              <p><Icon name="alert" size={13} /> {t("xfer.keepOpen")}</p>
            </div>
          {/if}
        </div>
      {/key}
    </aside>
  </div>
</div>

<style>
  .xf {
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
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: var(--s3) var(--s4);
  }
  .tile + .tile {
    border-left: 1px solid var(--line);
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .big.sm {
    font-size: var(--fs-xl);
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

  /* --- main --- */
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
    background: var(--surface);
  }
  .table {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    --cols: 28px minmax(0, 1.5fr) minmax(0, 0.8fr) 84px 168px minmax(150px, 1fr) 32px;
  }
  .thead {
    display: flex;
    align-items: baseline;
    gap: var(--s3);
    min-height: 48px;
    padding: var(--s3) var(--s3) var(--s2) var(--s4);
  }
  .thead .btn {
    align-self: center;
  }
  .tcount {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    white-space: nowrap;
  }
  .tq {
    min-width: 0;
    font-size: var(--fs-sm);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cols,
  .row {
    display: grid;
    grid-template-columns: var(--cols);
    align-items: center;
    column-gap: var(--s3);
    padding: 0 var(--s3);
  }
  .cols {
    height: 34px;
    border-bottom: 1px solid var(--line);
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .c-num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .c-txt {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .c-act {
    display: flex;
    justify-content: flex-end;
  }
  .sub {
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .tbody {
    flex: 1 1 0;
    overflow-y: auto;
    min-height: 0;
    padding-bottom: var(--s2);
  }
  .row {
    position: relative;
    height: 40px;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .row:hover {
    background: var(--hover);
  }
  .row.cur {
    background: linear-gradient(90deg, var(--row-sel), var(--accent-soft), var(--row-sel));
    background-size: 220% 100%;
    animation: row-glow 2.4s ease-in-out infinite alternate;
  }
  @keyframes row-glow {
    from {
      background-position: 0% 0;
    }
    to {
      background-position: 100% 0;
    }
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
  .ic {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--r-xs);
    background: var(--bg-2);
    color: var(--muted);
  }
  .ic.liked {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .nm {
    font-size: var(--fs-md);
  }
  .okc {
    color: var(--ok);
  }
  .badc,
  .err {
    color: var(--bad);
  }
  .faint {
    color: var(--faint);
  }
  .row .pill {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .icon-only {
    width: 28px;
    padding: 0;
    flex: none;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s2);
    padding: var(--s8);
    color: var(--muted);
  }

  /* Fluent progress bar: 3px track, accent fill (ok once an item is done). */
  .c-prog {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
  }
  .bar {
    display: block;
    flex: 1;
    height: 3px;
    border-radius: 99px;
    background: var(--line);
    overflow: hidden;
  }
  .fill {
    position: relative;
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    overflow: hidden;
    transition: width 0.25s var(--ease);
  }
  .fill.ok {
    background: var(--ok);
  }
  /* A soft light that sweeps along the fill while it is running. */
  .fill.run::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.55), transparent);
    transform: translateX(-100%);
    animation: sheen 1.5s linear infinite;
  }
  @keyframes sheen {
    to {
      transform: translateX(100%);
    }
  }
  .pc {
    flex: none;
    min-width: 64px;
    text-align: right;
    font-size: var(--fs-sm);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    font-size: var(--fs-sm);
    color: var(--text-2);
    cursor: pointer;
    white-space: nowrap;
  }
  .toggle input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
  }
  .sw {
    position: relative;
    width: 32px;
    height: 20px;
    border-radius: 99px;
    border: 1px solid var(--check);
    background: transparent;
    transition:
      background-color var(--t) var(--ease),
      border-color var(--t) var(--ease);
    flex: none;
  }
  .sw::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--muted);
    transition:
      transform var(--t) var(--ease),
      background-color var(--t) var(--ease);
  }
  .toggle input:checked + .sw {
    background: var(--accent);
    border-color: var(--accent);
  }
  .toggle input:checked + .sw::after {
    transform: translateX(12px);
    background: var(--on-accent);
  }
  .toggle input:focus-visible + .sw {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  /* --- side pane --- */
  .detail {
    overflow-y: auto;
  }
  .dwrap {
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    padding: var(--s4);
  }
  .dh {
    display: flex;
    align-items: flex-start;
    gap: var(--s3);
  }
  .art,
  .seal {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
  }
  .seal {
    background: var(--ok-soft);
    color: var(--ok);
    animation: seal-in 520ms cubic-bezier(0.34, 1.56, 0.64, 1) both;
  }
  .seal.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  @keyframes seal-in {
    from {
      transform: scale(0.4);
      opacity: 0;
    }
  }
  .live {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 8px;
    vertical-align: middle;
    border-radius: 50%;
    background: var(--accent);
    animation: live-pulse 1.6s ease-out infinite;
  }
  @keyframes live-pulse {
    0% {
      box-shadow: 0 0 0 0 var(--accent-line);
      transform: scale(0.85);
    }
    60% {
      box-shadow: 0 0 0 8px transparent;
      transform: scale(1);
    }
    100% {
      box-shadow: 0 0 0 0 transparent;
      transform: scale(0.85);
    }
  }
  .cur {
    position: relative;
    min-height: 1.4em;
    overflow: hidden;
  }
  .curin {
    display: block;
  }
  .recent {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .rh {
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .recent ul {
    list-style: none;
    margin: 0;
    padding: 0;
    height: 96px; /* four rows, reserved so entries never shift the pane */
    overflow: hidden;
  }
  .recent li {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 24px;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .recent li :global(svg) {
    flex: none;
    color: var(--ok);
  }
  .rn {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .ovs.eta {
    margin-top: -2px;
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
  }
  .dt p {
    margin-top: 2px;
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .badlink {
    display: inline;
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    color: var(--bad);
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: var(--bad-line);
    text-underline-offset: 3px;
  }
  .badlink:hover {
    text-decoration-color: currentColor;
  }

  .ov {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: var(--s3);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--bg);
  }
  .ovb {
    font-family: var(--font-display);
    font-size: var(--fs-2xl);
    line-height: 36px;
    font-variant-numeric: tabular-nums;
  }
  .bar.wide {
    flex: none;
  }
  .ovs {
    font-size: var(--fs-xs);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .props {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr);
    gap: var(--s2) var(--s3);
    margin: 0;
    font-size: var(--fs-sm);
  }
  .props dt {
    color: var(--muted);
  }
  .props dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .full {
    width: 100%;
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

  .miss {
    border-top: 1px solid var(--line);
    padding-top: var(--s3);
    scroll-margin-top: var(--s3);
  }
  .mh {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }
  .mh h3 {
    font-size: var(--fs-lg);
  }
  .gbadge {
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    background: var(--bad-soft);
    color: var(--bad);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .mb {
    margin-top: 2px;
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
    margin-top: var(--s3);
  }
  .mlist {
    list-style: none;
    margin: var(--s3) 0 0;
    padding: 0;
  }
  .mlist li {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }
  .mdot {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 2px;
  }
  .mdot.nf {
    background: var(--bad);
  }
  .mdot.sk {
    background: var(--faint);
  }
  .mm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .m1,
  .m2 {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .m1 {
    font-size: var(--fs-sm);
  }
  .m2 {
    font-size: var(--fs-xs);
    color: var(--muted);
  }

  @media (max-width: 1180px) {
    .table {
      --cols: 28px minmax(0, 1.5fr) 0 76px 150px minmax(130px, 1fr) 32px;
    }
    .c-tg {
      visibility: hidden;
    }
    .main {
      grid-template-columns: minmax(0, 1fr) 300px;
    }
  }
  @media (max-width: 900px) {
    .main {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .detail {
      max-height: 40vh;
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
