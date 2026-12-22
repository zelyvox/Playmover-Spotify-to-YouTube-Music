<script lang="ts">
  // Listening report, Argus dashboard: a header with the Top 100 action,
  // metric tiles, two ranked tables with inline bars, then the charts.
  import { app } from "$lib/state.svelte";
  import { t, num, i18n, type Key } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import BarChart from "./BarChart.svelte";

  const r = $derived(app.listening);
  const hours = $derived(r ? r.totalMinutes / 60 : 0);
  const peakHour = $derived(r && r.byHour.length ? r.byHour.indexOf(Math.max(...r.byHour)) : 0);
  const WD: Key[] = ["wd.mon", "wd.tue", "wd.wed", "wd.thu", "wd.fri", "wd.sat", "wd.sun"];
  const peakDay = $derived(r && r.byWeekday.length ? r.byWeekday.indexOf(Math.max(...r.byWeekday)) : 0);
  const topTrackMax = $derived(r?.topTracks[0]?.minutes || 1);
  const topArtistMax = $derived(r?.topArtists[0]?.minutes || 1);

  /** Days the history spans, first to last play (at least one). */
  const spanDays = $derived.by(() => {
    if (!r?.firstDate || !r.lastDate) return 1;
    const a = new Date(r.firstDate.slice(0, 10) + "T00:00:00").getTime();
    const b = new Date(r.lastDate.slice(0, 10) + "T00:00:00").getTime();
    if (isNaN(a) || isNaN(b)) return 1;
    return Math.max(1, Math.round((b - a) / 86400000) + 1);
  });

  function fmtDate(iso: string | null) {
    if (!iso) return "—";
    const d = new Date(iso.slice(0, 10) + "T00:00:00");
    if (isNaN(d.getTime())) return iso;
    return d.toLocaleDateString(i18n.tag, { day: "numeric", month: "long", year: "numeric" });
  }
  function monthLabel(m: string, withYear: boolean) {
    const d = new Date(m + "-01T00:00:00");
    if (isNaN(d.getTime())) return m;
    return d.toLocaleDateString(i18n.tag, withYear ? { month: "short", year: "2-digit" } : { month: "short" });
  }
  /** Monday-first index to the locale's full weekday name (1 Jan 2024 was a Monday). */
  function longDay(i: number) {
    return new Date(2024, 0, 1 + i).toLocaleDateString(i18n.tag, { weekday: "long" });
  }
  const fmtMin = (v: number) => t("rep.minutes", { n: Math.round(v) });
  /** Minutes under an hour, hours above. */
  const fmtTime = (min: number) => (min >= 60 ? t("rep.hoursShort", { n: Math.round(min / 60) }) : fmtMin(min));
  const multiYear = $derived(r ? new Set(r.byMonth.map((m) => m.month.slice(0, 4))).size > 1 : false);
  const hh = (h: number) => `${String(h).padStart(2, "0")}:00`;

  function transferTop() {
    app.addTop100(t("rep.top100Name"));
    app.toast("success", t("rep.top100Added"), t("rep.top100AddedBody"));
    app.go(app.ytm ? 2 : 1);
  }
</script>

{#if !r}
  <div class="emptyw">
    <div class="empty card">
      <div class="eic"><Icon name="chart" size={22} stroke={1.6} /></div>
      <h2>{t("rep.emptyTitle")}</h2>
      <p class="muted">{app.source === "export" ? t("rep.emptyNoHistory") : t("rep.emptyBody")}</p>
      <button class="btn primary" onclick={() => app.goToExport()}><Icon name="archive" size={16} /> {t("rep.emptyCta")}</button>
    </div>
  </div>
{:else}
  <div class="rep">
    <div class="inner">
      <header class="top">
        <div class="ttl">
          <h1>{t("rep.title")}</h1>
          <span class="period">{t("rep.period", { from: fmtDate(r.firstDate), to: fmtDate(r.lastDate) })}</span>
        </div>
        <div class="spacer"></div>
        {#if r.topTracks.length}
          <span class="ctab">{t("rep.ctaBody")}</span>
          <button class="btn primary" onclick={transferTop} title={t("rep.ctaTitle", { n: Math.min(100, r.topTracks.length) })}>
            <Icon name="heart" size={14} /> {t("rep.cta")}
          </button>
        {/if}
      </header>

      <div class="tiles">
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c1)"></span>{t("rep.tile.time")}</span>
          <span class="big">{num(Math.round(hours))}<span class="of">{t("rep.hours")}</span></span>
          <span class="tl3">{t("rep.tile.perDay", { n: Math.round(r.totalMinutes / spanDays) })}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c2)"></span>{t("rep.tile.plays")}</span>
          <span class="big">{num(r.totalPlays)}</span>
          <span class="tl3">{t("rep.tile.days", { n: Math.round(r.totalMinutes / 1440) })}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c3)"></span>{t("rep.topArtist")}</span>
          <span class="big txt" title={r.topArtists[0]?.name}>{r.topArtists[0]?.name ?? "—"}</span>
          <span class="tl3">
            {#if r.topArtists[0]}{fmtTime(r.topArtists[0].minutes)} · {t("rep.plays", { n: r.topArtists[0].plays })}{:else}—{/if}
          </span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c4)"></span>{t("rep.topTrack")}</span>
          <span class="big txt" title={r.topTracks[0]?.title}>{r.topTracks[0]?.title ?? "—"}</span>
          <span class="tl3">{r.topTracks[0]?.artist ?? "—"}</span>
        </div>
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--accent)"></span>{t("rep.peakHour")}</span>
          <span class="big">{hh(peakHour)}</span>
          <span class="tl3">{t("rep.tile.peakDay", { day: longDay(peakDay) })}</span>
        </div>
      </div>

      <div class="grid2">
        <section class="card pane">
          <div class="ph">
            <h3>{t("rep.topTracks")}</h3>
            <span class="gbadge">{num(Math.min(10, r.topTracks.length))}</span>
          </div>
          <div class="cols" role="presentation">
            <span class="c-n">#</span>
            <span>{t("rep.col.track")}</span>
            <span></span>
            <span class="c-r">{t("rep.col.plays")}</span>
            <span class="c-r">{t("rep.col.time")}</span>
          </div>
          <ol class="rank">
            {#each r.topTracks.slice(0, 10) as tt, i (i)}
              <li>
                <span class="c-n">{i + 1}</span>
                <span class="c-t" title="{tt.title} · {tt.artist}">{tt.title}<span class="muted">{" · "}{tt.artist}</span></span>
                <span class="rb"><span style:width="{(tt.minutes / topTrackMax) * 100}%" style:background="var(--c1)"></span></span>
                <span class="c-r">{num(tt.plays)}</span>
                <span class="c-r muted">{fmtTime(tt.minutes)}</span>
              </li>
            {/each}
          </ol>
        </section>
        <section class="card pane">
          <div class="ph">
            <h3>{t("rep.topArtists")}</h3>
            <span class="gbadge">{num(Math.min(10, r.topArtists.length))}</span>
          </div>
          <div class="cols" role="presentation">
            <span class="c-n">#</span>
            <span>{t("rep.col.artist")}</span>
            <span></span>
            <span class="c-r">{t("rep.col.plays")}</span>
            <span class="c-r">{t("rep.col.time")}</span>
          </div>
          <ol class="rank">
            {#each r.topArtists.slice(0, 10) as a, i (i)}
              <li>
                <span class="c-n">{i + 1}</span>
                <span class="c-t" title={a.name}>{a.name}</span>
                <span class="rb"><span style:width="{(a.minutes / topArtistMax) * 100}%" style:background="var(--c2)"></span></span>
                <span class="c-r">{num(a.plays)}</span>
                <span class="c-r muted">{fmtTime(a.minutes)}</span>
              </li>
            {/each}
          </ol>
        </section>
      </div>

      <div class="grid2">
        <section class="card pane">
          <div class="ph">
            <h3>{t("rep.byHour")}</h3>
            <span class="pk">{t("rep.tile.peak", { v: hh(peakHour) })}</span>
          </div>
          <BarChart
            values={r.byHour}
            labels={r.byHour.map((_, h) => String(h).padStart(2, "0"))}
            title={t("rep.byHour")}
            format={fmtMin}
            width={420}
            height={160}
            showEvery={3}
            color="var(--c1)"
          />
        </section>
        <section class="card pane">
          <div class="ph">
            <h3>{t("rep.byWeekday")}</h3>
            <span class="pk">{t("rep.tile.peak", { v: longDay(peakDay) })}</span>
          </div>
          <BarChart
            values={r.byWeekday}
            labels={WD.map((k) => t(k))}
            title={t("rep.byWeekday")}
            format={fmtMin}
            width={420}
            height={160}
            color="var(--c2)"
          />
        </section>
      </div>

      {#if r.byMonth.length}
        <section class="card pane">
          <div class="ph">
            <h3>{t("rep.byMonth")}</h3>
          </div>
          <BarChart
            values={r.byMonth.map((m) => m.minutes)}
            labels={r.byMonth.map((m) => monthLabel(m.month, multiYear))}
            title={t("rep.byMonth")}
            format={fmtMin}
            width={860}
            height={160}
            showEvery={Math.max(1, Math.ceil(r.byMonth.length / 12))}
            color="var(--c4)"
          />
        </section>
      {/if}
      <p class="foot">{t("rep.footnote")}</p>
    </div>
  </div>
{/if}

<style>
  .emptyw {
    height: 100%;
    display: grid;
    place-items: center;
    padding: var(--s4);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: var(--s2);
    width: min(520px, 100%);
    padding: var(--s10) var(--s8);
  }
  .empty h2 {
    font-size: var(--fs-lg);
  }
  .empty p {
    margin-bottom: var(--s3);
  }
  .eic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r-lg);
    background: var(--bg-2);
    color: var(--muted);
    margin-bottom: var(--s2);
  }

  /* The dashboard scrolls inside the page, like the other wide pages. */
  .rep {
    height: 100%;
    overflow-y: auto;
    container-type: inline-size;
  }
  .inner {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
    padding-bottom: var(--s2);
  }
  .spacer {
    flex: 1;
  }

  .top {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-height: 40px;
    padding: 0 var(--s1);
  }
  .ttl {
    display: flex;
    align-items: baseline;
    gap: var(--s3);
    min-width: 0;
  }
  .ttl h1 {
    font-size: var(--fs-xl);
    line-height: 28px;
    white-space: nowrap;
  }
  .period {
    font-size: var(--fs-sm);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ctab {
    min-width: 0;
    font-size: var(--fs-sm);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .top .btn {
    flex: none;
  }

  /* --- tiles --- */
  .tiles {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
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
  /* Names: same row height, a step smaller so more of them fits. */
  .big.txt {
    font-size: var(--fs-xl);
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

  /* --- cards --- */
  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s3);
  }
  .pane {
    min-width: 0;
    padding: var(--s3) var(--s4) var(--s3);
  }
  .ph {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-bottom: var(--s2);
  }
  .ph h3 {
    font-size: var(--fs-md);
    font-weight: 600;
  }
  .gbadge {
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    background: var(--bg-2);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .pk {
    margin-left: auto;
    font-size: var(--fs-xs);
    color: var(--muted);
  }

  /* Ranked tables: one 34px header, 32px rows, an inline bar per row. */
  .cols,
  .rank li {
    display: grid;
    grid-template-columns: 24px minmax(0, 1fr) minmax(48px, 0.6fr) 56px 56px;
    align-items: center;
    column-gap: var(--s3);
  }
  .cols {
    height: 30px;
    border-bottom: 1px solid var(--line);
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .rank {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .rank li {
    height: 32px;
    font-size: var(--fs-sm);
  }
  .rank li + li {
    border-top: 1px solid var(--line);
  }
  .c-n {
    text-align: right;
    font-size: var(--fs-xs);
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }
  .rank li:nth-child(-n + 3) .c-n {
    color: var(--text);
    font-weight: 600;
  }
  .c-t {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .c-r {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .muted {
    color: var(--muted);
  }
  .rb {
    display: block;
    height: 3px;
    border-radius: 99px;
    background: var(--line);
    overflow: hidden;
  }
  .rb span {
    display: block;
    height: 100%;
    border-radius: inherit;
    transform-origin: left center;
    animation: grow-x 0.6s var(--ease) both;
  }
  .rank li:nth-child(2) .rb span { animation-delay: 30ms; }
  .rank li:nth-child(3) .rb span { animation-delay: 60ms; }
  .rank li:nth-child(4) .rb span { animation-delay: 90ms; }
  .rank li:nth-child(5) .rb span { animation-delay: 120ms; }
  .rank li:nth-child(n + 6) .rb span { animation-delay: 150ms; }
  @keyframes grow-x {
    from {
      transform: scaleX(0);
    }
  }

  .foot {
    padding: 0 var(--s1);
    font-size: var(--fs-xs);
    color: var(--faint);
  }

  @container (max-width: 1000px) {
    .tiles {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .tile:nth-child(4) {
      border-left: 0;
    }
    .tile:nth-child(n + 4) {
      border-top: 1px solid var(--line);
    }
    .ctab {
      display: none;
    }
  }
  @container (max-width: 760px) {
    .grid2 {
      grid-template-columns: 1fr;
    }
  }
</style>
