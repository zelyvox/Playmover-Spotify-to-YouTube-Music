<script lang="ts">
  import { fly, slide } from "svelte/transition";
  import { dur, stagger, easeOut } from "$lib/motion.svelte";
  import { app } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { updater } from "$lib/updater.svelte";
  import { t, num, type Key } from "$lib/i18n/index.svelte";
  import type { MissingRow, Privacy } from "$lib/types";
  import Icon from "./Icon.svelte";

  const plan = $derived(app.buildPlan());
  const totalSongs = $derived(plan.items.reduce((n, i) => n + i.videoIds.length, 0));
  const missing: MissingRow[] = $derived(app.report ? app.missingRows() : []);

  const ICON = { liked: "heart", playlist: "list", albums: "disc" } as const;
  const MSG: Record<string, Key> = {
    creating: "xfer.msg.creating",
    adding: "xfer.msg.adding",
    liking: "xfer.msg.liking",
    saving: "xfer.msg.saving",
  };

  const PRIV: Record<Privacy, Key> = {
    PRIVATE: "privacy.private",
    UNLISTED: "privacy.unlisted",
    PUBLIC: "privacy.public",
  };

  async function start() {
    const p = app.buildPlan();
    // An update install closes the app; never start a job under it.
    if (!p.items.length || app.transferring || updater.status === "downloading") return;
    const jobId = api.newJobId();
    app.transferJobId = jobId;
    app.transferProgress = {};
    app.report = null;
    const un = await api.onTransferProgress((e) => {
      if (e.jobId !== jobId) return;
      app.transferProgress[e.item] = { done: e.done, total: e.total, message: e.message };
    });
    try {
      app.report = await api.runTransfer(jobId, p);
      const added = app.report.items.reduce((n, i) => n + i.added, 0);
      if (app.report.cancelled) app.toast("info", t("xfer.cancelledToast"), t("xfer.addedSoFar", { n: added }));
      else app.toast("success", t("xfer.doneToast"), t("xfer.addedSoFar", { n: added }));
    } catch (e) {
      app.error(e, t("xfer.error"));
    } finally {
      un();
      app.transferJobId = null;
    }
  }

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
      const path = await api.saveReportCsv(app.report, t("xfer.saveTitle"), `nakil-${stamp()}.csv`);
      if (!path) return;
      app.toast("success", t("xfer.saved"), path);
    } catch (e) {
      app.error(e, t("xfer.saveError"));
    }
  }

  async function saveMissing() {
    try {
      const path = await api.saveMissingReport(missing, t("xfer.missingSaveTitle"), `nakil-${t("xfer.missingFile")}-${stamp()}.html`);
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
</script>

{#if !app.report && !app.transferring}
  <!-- plan review -->
  <div class="plan card">
    <div class="ph">
      <div>
        <h3>{t("xfer.planTitle")}</h3>
        <p class="muted">{t("xfer.planBody", { lists: plan.items.length, songs: totalSongs })}</p>
      </div>
    </div>
    <ul class="items">
      {#each plan.items as it, i (it.sourceId ?? it.name)}
        {@const sync = it.sourceId ? app.sync[it.sourceId] : undefined}
        <li class="it" in:fly={{ y: 8, duration: dur(260), delay: stagger(i), easing: easeOut }}>
          <span class="ic" class:liked={it.kind === "liked"}><Icon name={ICON[it.kind]} size={16} /></span>
          <div class="im">
            <span class="nm">{it.name}</span>
            <span class="sub">
              {#if it.kind === "albums"}
                {t("albums.count", { n: it.albums?.length ?? 0 })} · {t("albums.toLibrary")}
              {:else}
                {t("common.songs", { n: it.videoIds.length })} ·
                {it.kind === "liked" ? t("xfer.asLikes") : t(PRIV[it.privacy])}
              {/if}
            </span>
          </div>
          {#if sync?.previouslyTransferred && it.sourceId}
            {@const sid = it.sourceId}
            <label class="toggle">
              <input
                type="checkbox"
                checked={app.isOnlyNew(sid)}
                onchange={(e) => (app.onlyNew[sid] = e.currentTarget.checked)}
              />
              <span class="sw" aria-hidden="true"></span>
              <span>{t("xfer.onlyNew")}</span>
              {#if sync.newTracks}<span class="pill ok">{t("sel.newTracks", { n: sync.newTracks })}</span>{/if}
            </label>
          {/if}
        </li>
      {:else}
        <li class="muted empty">{t("xfer.nothing")}</li>
      {/each}
    </ul>
    <div class="pf">
      <div class="spacer"></div>
      <button class="btn primary lg" onclick={start} disabled={!plan.items.length || updater.status === "downloading"}>
        <Icon name="arrowRight" size={17} stroke={2.2} />
        {t("xfer.start")}
      </button>
    </div>
  </div>
{:else}
  {#if app.report}
    <div class="done card" transition:slide={{ duration: dur(260), easing: easeOut }}>
      <div class="dh">
        <div class="seal" class:warn={app.report.cancelled}>
          <Icon name={app.report.cancelled ? "alert" : "check"} size={24} stroke={2.4} />
        </div>
        <div>
          <h2>{app.report.cancelled ? t("xfer.cancelledTitle") : t("xfer.doneTitle")}</h2>
          <p class="muted">
            {t("xfer.doneBody", { added: totals.added, lists: app.report.items.length })}
            {#if totals.failed}<span class="bad">{" · "}{t("xfer.failedCount", { n: totals.failed })}</span>{/if}
          </p>
        </div>
        <div class="spacer"></div>
        <button class="btn" onclick={saveCsv}><Icon name="download" size={16} /> {t("xfer.saveCsv")}</button>
      </div>
    </div>
  {/if}

  <div class="items card">
    {#if app.report}
      {#each app.report.items as it (it.name)}
        <div class="rep">
          <span class="ic" class:liked={it.kind === "liked"}><Icon name={ICON[it.kind]} size={16} /></span>
          <div class="im">
            <span class="nm">{it.name}</span>
            <span class="sub">
              <span class="okc">{it.kind === "albums" ? t("albums.saved", { n: it.added }) : t("xfer.added", { n: it.added })}</span>
              {#if it.failed}<span class="badc">{" · "}{it.kind === "albums" ? t("albums.notFound", { n: it.failed }) : t("xfer.failed", { n: it.failed })}</span>{/if}
              {#if it.error}<span class="err">{" · "}{it.error}</span>{/if}
            </span>
          </div>
          {#if it.playlistId}
            <button class="btn sm" onclick={() => api.openExternal(`https://music.youtube.com/playlist?list=${it.playlistId}`)}>
              {t("xfer.open")} <Icon name="external" size={14} />
            </button>
          {/if}
        </div>
      {/each}
    {:else}
      {#each plan.items as it (it.sourceId ?? it.name)}
        {@const p = app.transferProgress[it.name]}
        {@const frac = p && p.total ? p.done / p.total : 0}
        <div class="rep live">
          <span class="ic" class:liked={it.kind === "liked"}><Icon name={ICON[it.kind]} size={16} /></span>
          <div class="im">
            <div class="row1">
              <span class="nm">{it.name}</span>
              <span class="sub">{p ? (MSG[p.message] ? t(MSG[p.message]) : p.message) : t("xfer.queued")}</span>
            </div>
            <div class="bar" role="progressbar" aria-label={it.name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(frac * 100)}>
              <div class="fill" class:idle={!p} style:transform="scaleX({frac})"></div>
            </div>
          </div>
          <span class="pc">{p ? `${num(p.done)}/${num(p.total)}` : ""}</span>
        </div>
      {/each}
      <div class="pf">
        <span class="muted small">{t("xfer.keepOpen")}</span>
        <div class="spacer"></div>
        <button class="btn danger" onclick={cancel}><Icon name="stop" size={14} /> {t("common.cancel")}</button>
      </div>
    {/if}
  </div>

  {#if app.report}
    <section class="missing card">
      <div class="mh">
        <div>
          <h3>{t("xfer.missingTitle")}</h3>
          <p class="muted">{missing.length ? t("xfer.missingBody", { n: missing.length }) : t("xfer.missingNone")}</p>
        </div>
        <div class="spacer"></div>
        {#if missing.length}
          <button class="btn" onclick={saveMissing}><Icon name="download" size={16} /> {t("xfer.missingSave")}</button>
        {/if}
      </div>
      {#if missing.length}
        <ul class="mlist">
          {#each missing as m, i (i)}
            <li>
              <span class="pill {m.reason === 'skipped' ? 'neutral' : 'bad'}">
                {m.reason === "skipped" ? t("match.st.skipped") : t("match.st.notFound")}
              </span>
              <div class="im">
                <span class="nm">{m.title}</span>
                <span class="sub">{m.artists.join(", ")}{#if m.playlist}{" · "}{m.playlist}{/if}</span>
              </div>
              <button class="btn sm ghost" onclick={() => ytSearch(m)}>
                <Icon name="search" size={14} /> {t("xfer.searchYt")}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
{/if}

<style>
  .spacer {
    flex: 1;
  }
  .small {
    font-size: 12.5px;
  }
  .plan,
  .items,
  .done,
  .missing {
    margin-bottom: 16px;
  }
  .plan {
    padding: 20px 20px 16px;
  }
  .ph h3,
  .mh h3 {
    font-size: 16px;
  }
  .ph p,
  .mh p {
    font-size: 13.5px;
    margin-top: 2px;
  }
  ul.items {
    list-style: none;
    margin: 16px 0 0;
    padding: 0;
    border-top: 1px solid var(--line);
  }
  .it,
  .rep {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 4px;
    border-bottom: 1px solid var(--line);
  }
  .items.card {
    padding: 4px 18px;
  }
  .items.card .rep:last-of-type {
    border-bottom: 0;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: 10px;
    background: linear-gradient(135deg, #273041, #1b212b);
    border: 1px solid var(--line);
    color: var(--text-2);
  }
  .ic.liked {
    background: linear-gradient(135deg, rgba(62, 212, 155, 0.35), rgba(159, 140, 255, 0.35));
    color: #fff;
  }
  .im {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .row1 {
    display: flex;
    align-items: baseline;
    gap: 12px;
    justify-content: space-between;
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .okc {
    color: var(--ok);
  }
  .badc,
  .bad {
    color: var(--bad);
  }
  .err {
    color: #ff9fb0;
  }
  .empty {
    padding: 20px 4px;
  }
  .pf {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-top: 14px;
  }
  .items.card .pf {
    padding: 12px 0 14px;
    border-top: 1px solid var(--line);
  }

  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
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
    width: 34px;
    height: 20px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.14);
    transition: background 0.2s;
    flex: none;
  }
  .sw::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.2s var(--ease);
  }
  .toggle input:checked + .sw {
    background: var(--grad);
  }
  .toggle input:checked + .sw::after {
    transform: translateX(14px);
  }
  .toggle input:focus-visible + .sw {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  .bar {
    margin-top: 8px;
    height: 6px;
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
  .pc {
    width: 76px;
    text-align: right;
    font-size: 12.5px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .done {
    padding: 22px;
    background:
      radial-gradient(500px 180px at 0% 0%, rgba(62, 212, 155, 0.12), transparent 70%),
      radial-gradient(500px 180px at 100% 100%, rgba(242, 97, 122, 0.08), transparent 70%),
      var(--surface);
  }
  .dh {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }
  .dh h2 {
    font-size: 21px;
  }
  .seal {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 16px;
    background: var(--grad);
    color: #0b0d12;
    box-shadow: 0 14px 34px -14px rgba(62, 212, 155, 0.6);
  }
  .seal.warn {
    background: rgba(243, 182, 91, 0.2);
    color: var(--warn);
    box-shadow: none;
  }

  .missing {
    padding: 20px;
  }
  .mh {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .mlist {
    list-style: none;
    margin: 14px 0 0;
    padding: 0;
    max-height: 360px;
    overflow-y: auto;
    border-top: 1px solid var(--line);
  }
  .mlist li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 2px;
    border-bottom: 1px solid var(--line);
  }
  .mlist .pill {
    width: 96px;
    justify-content: center;
    flex: none;
  }

  .seal {
    animation: seal-in 0.5s var(--ease-spring) both;
  }
  @keyframes seal-in {
    from {
      transform: scale(0.6);
      opacity: 0;
    }
  }
</style>
