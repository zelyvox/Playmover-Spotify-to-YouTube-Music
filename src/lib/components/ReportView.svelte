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
    <div class="eic"><Icon name="chart" size={30} stroke={1.5} /></div>
    <h2>{t("rep.emptyTitle")}</h2>
    <p class="muted">{app.source === "export" ? t("rep.emptyNoHistory") : t("rep.emptyBody")}</p>
    <button class="btn primary" onclick={() => app.go(0)}><Icon name="archive" size={16} /> {t("rep.emptyCta")}</button>
  </div>
{:else}
  <div class="hero card">
    <div class="hglow" aria-hidden="true"></div>
    <div class="hl">
      <div class="eyebrow">{t("rep.period", { from: fmtDate(r.firstDate), to: fmtDate(r.lastDate) })}</div>
      <div class="hours">
        <span class="grad-text">{num(Math.round(hours))}</span>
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
      <div class="cic"><Icon name="heart" size={20} /></div>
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
        width={380}
        height={170}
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
        width={380}
        height={170}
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
        height={120}
        showEvery={Math.max(1, Math.ceil(r.byMonth.length / 12))}
      />
    </section>
  {/if}
  <p class="foot faint">{t("rep.footnote")}</p>
{/if}

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 48px 28px;
  }
  .empty h2 {
    font-size: 20px;
  }
  .empty p {
    max-width: 480px;
    margin-bottom: 8px;
  }
  .eic {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 20px;
    background: var(--grad-soft);
    border: 1px solid var(--line-2);
    margin-bottom: 4px;
  }

  .hero {
    position: relative;
    overflow: hidden;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr);
    gap: 24px;
    padding: 26px;
    margin-bottom: 14px;
  }
  .hglow {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(420px 220px at 0% 0%, rgba(62, 212, 155, 0.14), transparent 70%),
      radial-gradient(420px 240px at 100% 100%, rgba(242, 97, 122, 0.12), transparent 70%),
      radial-gradient(300px 200px at 60% 0%, rgba(159, 140, 255, 0.12), transparent 70%);
    pointer-events: none;
  }
  .hl,
  .facts {
    position: relative;
  }
  .eyebrow {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .hours {
    margin: 6px 0 8px;
    font-family: var(--font-display);
    font-weight: 750;
    letter-spacing: -0.04em;
    line-height: 1;
  }
  .hours .grad-text {
    font-size: 64px;
  }
  .unit {
    font-size: 20px;
    font-weight: 600;
    color: var(--text-2);
    letter-spacing: -0.01em;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    align-content: center;
  }
  .fact {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 14px;
    border-radius: 12px;
    background: rgba(10, 12, 16, 0.45);
    border: 1px solid var(--line);
    min-width: 0;
  }
  .fl {
    font-size: 11.5px;
    color: var(--muted);
  }
  .fv {
    font-weight: 650;
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .cta {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
    margin-bottom: 14px;
    border: 1px solid transparent;
    background:
      linear-gradient(var(--surface), var(--surface)) padding-box,
      var(--grad) border-box;
  }
  .cic {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: var(--grad);
    color: #0b0d12;
    flex: none;
  }
  .ct {
    flex: 1;
    display: flex;
    flex-direction: column;
    font-size: 13.5px;
    min-width: 0;
  }

  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-bottom: 14px;
  }
  .pane {
    padding: 18px 20px;
  }
  .wide {
    margin-bottom: 14px;
  }
  .pane h3 {
    font-size: 14.5px;
    margin-bottom: 12px;
  }
  .rank {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .rank li {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
  }
  .rn {
    font-size: 12px;
    font-weight: 700;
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
    font-weight: 550;
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .r2 {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rb {
    display: block;
    height: 3px;
    margin-top: 5px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.05);
    overflow: hidden;
  }
  .rb span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--grad);
    transform-origin: left center;
    animation: grow-x 0.7s var(--ease) both;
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
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .foot {
    font-size: 12px;
  }

  @media (max-width: 1060px) {
    .hero {
      grid-template-columns: 1fr;
    }
  }
  @media (max-width: 860px) {
    .grid2 {
      grid-template-columns: 1fr;
    }
  }
</style>
