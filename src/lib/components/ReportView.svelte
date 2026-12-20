<script lang="ts">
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
  const multiYear = $derived(r ? new Set(r.byMonth.map((m) => m.month.slice(0, 4))).size > 1 : false);

  function transferTop() {
    app.addTop100(t("rep.top100Name"));
    app.toast("success", t("rep.top100Added"), t("rep.top100AddedBody"));
    app.go(app.ytm ? 2 : 1);
  }
</script>

{#if !r}
  <div class="empty card">
    <div class="eic"><Icon name="chart" size={22} stroke={1.6} /></div>
    <h2>{t("rep.emptyTitle")}</h2>
    <p class="muted">{app.source === "export" ? t("rep.emptyNoHistory") : t("rep.emptyBody")}</p>
    <button class="btn primary" onclick={() => app.go(0)}><Icon name="archive" size={16} /> {t("rep.emptyCta")}</button>
  </div>
{:else}
  <div class="report">
  <div class="hero card">
    <div class="hl">
      <div class="period">{t("rep.period", { from: fmtDate(r.firstDate), to: fmtDate(r.lastDate) })}</div>
      <div class="hours">
        <span class="hv">{num(Math.round(hours))}</span>
        <span class="unit">{t("rep.hours")}</span>
      </div>
      <p class="muted">{t("rep.heroLine", { plays: r.totalPlays, days: Math.round(r.totalMinutes / 1440) })}</p>
    </div>
    <div class="facts">
      {#if r.topArtists[0]}
        <div class="fact">
          <span class="fl">{t("rep.topArtist")}</span>
          <span class="fv">{r.topArtists[0].name}</span>
        </div>
      {/if}
      {#if r.topTracks[0]}
        <div class="fact">
          <span class="fl">{t("rep.topTrack")}</span>
          <span class="fv">{r.topTracks[0].title}</span>
        </div>
      {/if}
      <div class="fact">
        <span class="fl">{t("rep.peakHour")}</span>
        <span class="fv">{String(peakHour).padStart(2, "0")}:00</span>
      </div>
      <div class="fact">
        <span class="fl">{t("rep.peakDay")}</span>
        <span class="fv">{longDay(peakDay)}</span>
      </div>
    </div>
  </div>

  {#if r.topTracks.length}
    <div class="cta card">
      <div class="cic"><Icon name="heart" size={18} /></div>
      <div class="ct">
        <strong>{t("rep.ctaTitle", { n: Math.min(100, r.topTracks.length) })}</strong>
        <span class="muted">{t("rep.ctaBody")}</span>
      </div>
      <button class="btn primary" onclick={transferTop}>{t("rep.cta")} <Icon name="arrowRight" size={16} /></button>
    </div>
  {/if}

  <div class="grid2">
    <section class="card pane">
      <h3>{t("rep.topTracks")}</h3>
      <ol class="rank">
        {#each r.topTracks.slice(0, 10) as tt, i (i)}
          <li>
            <span class="rn">{i + 1}</span>
            <div class="rm">
              <span class="r1">{tt.title}</span>
              <span class="r2">{tt.artist}</span>
              <span class="rb"><span style:width="{(tt.minutes / topTrackMax) * 100}%"></span></span>
            </div>
            <span class="rv">{t("rep.plays", { n: tt.plays })}</span>
          </li>
        {/each}
      </ol>
    </section>
    <section class="card pane">
      <h3>{t("rep.topArtists")}</h3>
      <ol class="rank">
        {#each r.topArtists.slice(0, 10) as a, i (i)}
          <li>
            <span class="rn">{i + 1}</span>
            <div class="rm">
              <span class="r1">{a.name}</span>
              <span class="r2">{t("rep.plays", { n: a.plays })}</span>
              <span class="rb"><span style:width="{(a.minutes / topArtistMax) * 100}%"></span></span>
            </div>
            <span class="rv">{t("rep.hoursShort", { n: Math.round(a.minutes / 60) })}</span>
          </li>
        {/each}
      </ol>
    </section>
  </div>

  <div class="grid2">
    <section class="card pane">
      <h3>{t("rep.byHour")}</h3>
      <BarChart
        values={r.byHour}
        labels={r.byHour.map((_, h) => String(h).padStart(2, "0"))}
        title={t("rep.byHour")}
        format={fmtMin}
        width={328}
        height={150}
        showEvery={3}
      />
    </section>
    <section class="card pane">
      <h3>{t("rep.byWeekday")}</h3>
      <BarChart
        values={r.byWeekday}
        labels={WD.map((k) => t(k))}
        title={t("rep.byWeekday")}
        format={fmtMin}
        width={328}
        height={150}
      />
    </section>
  </div>

  {#if r.byMonth.length}
    <section class="card pane wide">
      <h3>{t("rep.byMonth")}</h3>
      <BarChart
        values={r.byMonth.map((m) => m.minutes)}
        labels={r.byMonth.map((m) => monthLabel(m.month, multiYear))}
        title={t("rep.byMonth")}
        format={fmtMin}
        width={712}
        height={140}
        showEvery={Math.max(1, Math.ceil(r.byMonth.length / 12))}
      />
    </section>
  {/if}
  <p class="foot faint">{t("rep.footnote")}</p>
  </div>
{/if}

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: var(--s2);
    padding: var(--s12) var(--s8);
  }
  .empty h2 {
    font-size: var(--fs-lg);
  }
  .empty p {
    max-width: 480px;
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

  /* Hours on top, the four facts under a hairline: fits the ~750px column
     without squeezing long track names. */
  .hero {
    display: flex;
    flex-direction: column;
    gap: var(--s5);
    padding: var(--s6);
    margin-bottom: var(--s4);
  }
  .period {
    font-size: var(--fs-sm);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .hours {
    display: flex;
    align-items: baseline;
    gap: var(--s2);
    margin: var(--s2) 0;
    font-family: var(--font-display);
    line-height: 1;
  }
  .hv {
    font-size: var(--fs-3xl);
    font-weight: 600;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  .unit {
    font-size: var(--fs-lg);
    font-weight: 600;
    color: var(--text-2);
  }
  .hl p {
    font-size: var(--fs-sm);
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s4) var(--s6);
    padding-top: var(--s5);
    border-top: 1px solid var(--line);
  }
  .fact {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .fl {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .fv {
    font-weight: 600;
    font-size: var(--fs-md);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .cta {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s4) var(--s5);
    margin-bottom: var(--s4);
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .cic {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--surface);
    color: var(--accent);
    flex: none;
  }
  .ct {
    flex: 1;
    display: flex;
    flex-direction: column;
    font-size: var(--fs-sm);
    min-width: 0;
  }

  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s4);
    margin-bottom: var(--s4);
  }
  .pane {
    padding: var(--s4) var(--s5);
  }
  .wide {
    margin-bottom: var(--s4);
  }
  .pane h3 {
    font-size: var(--fs-lg);
    margin-bottom: var(--s3);
  }
  .rank {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
  .rank li {
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
  }
  .rn {
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }
  .rank li:nth-child(-n + 3) .rn {
    color: var(--text);
  }
  .rm {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .r1 {
    font-weight: 500;
    font-size: var(--fs-md);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .r2 {
    font-size: var(--fs-xs);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rb {
    display: block;
    height: 3px;
    margin-top: var(--s1);
    border-radius: 9px;
    background: var(--bg-2);
    overflow: hidden;
  }
  .rb span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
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
  .rv {
    font-size: var(--fs-xs);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .foot {
    font-size: var(--fs-xs);
  }

  /* Two panes side by side only while each keeps a readable width. */
  .report {
    container-type: inline-size;
  }
  @container (max-width: 600px) {
    .grid2 {
      grid-template-columns: 1fr;
    }
  }
</style>
