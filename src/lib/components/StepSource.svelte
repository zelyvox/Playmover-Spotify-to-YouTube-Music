<script lang="ts">
  import { onMount } from "svelte";
  import { fade, fly, slide } from "svelte/transition";
  import { dur, easeOut } from "$lib/motion.svelte";
  import Num from "./Num.svelte";
  import { app, errMessage, type SourceKind } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import type { SpotifyApiStatus } from "$lib/types";
  import Icon, { type IconName } from "./Icon.svelte";
  import CopyField from "./CopyField.svelte";
  import Rich from "./Rich.svelte";

  type Mode = "export" | "link" | "api";
  // `need` marks a badge that states a requirement (not a quality of the method).
  const MODES: { id: Mode; icon: IconName; title: Key; desc: Key; badge: Key; hint?: Key; need?: boolean }[] = [
    { id: "export", icon: "archive", title: "src.export.title", desc: "src.export.desc", badge: "src.export.badge" },
    { id: "link", icon: "link", title: "src.link.title", desc: "src.link.desc", badge: "src.link.badge" },
    { id: "api", icon: "key", title: "src.api.title", desc: "src.api.desc", badge: "src.api.badge", hint: "src.api.badgeHint", need: true },
  ];

  let mode = $state<Mode>("export");
  let loadingExport = $state(false);

  function loaded(lib: { liked: unknown[]; playlists: unknown[] }) {
    app.toast("success", t("src.loaded.toast"), t("src.loaded.toastBody", { liked: lib.liked.length, lists: lib.playlists.length }));
  }

  // --- export ---
  async function loadExport(directory: boolean) {
    if (loadingExport) return;
    loadingExport = true;
    try {
      // The dialog opens in the app core; null means the user cancelled it.
      const data = await api.spotifyLoadExport(
        directory,
        t(directory ? "src.export.pickFolderTitle" : "src.export.pickZipTitle"),
        t("src.export.filter"),
      );
      if (!data) return;
      app.setLibrary(data.library, "export", data.report);
      loaded(data.library);
    } catch (e) {
      app.error(e, t("src.export.readError"));
    } finally {
      loadingExport = false;
    }
  }

  // --- links ---
  type LinkEntry = {
    url: string;
    state: "loading" | "ok" | "error";
    name?: string;
    id?: string;
    count?: number;
    total?: number | null;
    truncated?: boolean;
    error?: string;
  };
  let linkInput = $state("");
  let links = $state<LinkEntry[]>([]);

  async function addLinks(e?: Event) {
    e?.preventDefault();
    const urls = linkInput
      .split(/[\s,]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    if (!urls.length) return;
    linkInput = "";
    await Promise.all(urls.map(loadLink));
  }

  async function loadLink(url: string) {
    links.push({ url, state: "loading" });
    const find = () => links.findIndex((l) => l.url === url && l.state === "loading");
    try {
      const res = await api.spotifyLoadPublic(url);
      const p = res.playlist;
      const i = find();
      if (i >= 0)
        links[i] = { url, state: "ok", name: p.name, id: p.id, count: p.tracks.length, total: res.total, truncated: res.truncated };
      app.addPlaylist(p, "link");
    } catch (err) {
      const i = find();
      if (i >= 0) links[i] = { url, state: "error", error: errMessage(err) };
    }
  }

  function removeLink(i: number) {
    const l = links[i];
    if (l.id) app.removePlaylist(l.id);
    links.splice(i, 1);
  }

  // --- api ---
  const REDIRECT = "http://127.0.0.1:43821/callback";
  let clientId = $state("");
  let apiStatus = $state<SpotifyApiStatus | null>(null);
  let apiBusy = $state<"" | "login" | "load" | "logout">("");

  onMount(async () => {
    try {
      apiStatus = await api.spotifyApiStatus();
      if (apiStatus.clientId) clientId = apiStatus.clientId;
    } catch {
      /* status is optional */
    }
  });

  async function apiLogin(e: Event) {
    e.preventDefault();
    apiBusy = "login";
    try {
      apiStatus = await api.spotifyApiLogin(clientId.trim());
      app.toast("success", t("src.api.connected"), apiStatus.displayName ?? "");
    } catch (err) {
      app.error(err, t("src.api.loginError"));
    } finally {
      apiBusy = "";
    }
  }
  async function apiLoad() {
    apiBusy = "load";
    try {
      const lib = await api.spotifyApiLoad();
      app.setLibrary(lib, "api");
      loaded(lib);
    } catch (e) {
      app.error(e, t("src.api.loadError"));
    } finally {
      apiBusy = "";
    }
  }
  async function apiLogout() {
    apiBusy = "logout";
    try {
      await api.spotifyApiLogout();
      apiStatus = { loggedIn: false, clientId: null, displayName: null };
    } catch (e) {
      app.error(e, t("src.api.logoutError"));
    } finally {
      apiBusy = "";
    }
  }

  const lib = $derived(app.library);
  const SOURCE_LABEL: Record<Exclude<SourceKind, "">, Key> = {
    export: "src.export.title",
    link: "src.link.title",
    api: "src.api.title",
  };

  function onTabKey(e: KeyboardEvent) {
    const idx = MODES.findIndex((m) => m.id === mode);
    let n = idx;
    if (e.key === "ArrowRight") n = (idx + 1) % MODES.length;
    else if (e.key === "ArrowLeft") n = (idx - 1 + MODES.length) % MODES.length;
    else return;
    e.preventDefault();
    mode = MODES[n].id;
    document.getElementById(`tab-${mode}`)?.focus();
  }
</script>

{#if lib}
  <div class="summary card" transition:slide={{ duration: dur(240), easing: easeOut }}>
    <div class="sum-head">
      <div class="okmark"><Icon name="check" size={18} stroke={2.6} /></div>
      <div>
        <h3>{t("src.ready")}</h3>
        <p class="muted">{t("src.readySource", { source: app.source ? t(SOURCE_LABEL[app.source]) : "" })}</p>
      </div>
      <div class="spacer"></div>
      {#if app.listening}
        <button class="btn sm" onclick={() => (app.view = "report")}>
          <Icon name="chart" size={15} /> {t("nav.report")}
        </button>
      {/if}
      <button
        class="btn sm ghost"
        onclick={() => {
          app.clearLibrary();
          links = [];
        }}
      >
        <Icon name="trash" size={15} /> {t("common.clear")}
      </button>
    </div>
    <div class="stats">
      <div class="stat">
        <span class="sv"><Num value={lib.liked.length} /></span>
        <span class="sl"><Icon name="heart" size={14} /> {t("src.stat.liked")}</span>
      </div>
      <div class="stat">
        <span class="sv"><Num value={lib.playlists.length} /></span>
        <span class="sl"><Icon name="list" size={14} /> {t("src.stat.playlists")}</span>
      </div>
      {#if lib.albums?.length}
        <div class="stat">
          <span class="sv"><Num value={lib.albums.length} /></span>
          <span class="sl"><Icon name="disc" size={14} /> {t("src.stat.albums")}</span>
        </div>
      {/if}
      <div class="stat">
        <span class="sv"><Num value={app.trackTotal} /></span>
        <span class="sl"><Icon name="music" size={14} /> {t("src.stat.total")}</span>
      </div>
      <div class="stat">
        <span class="sv dim"><Num value={lib.skipped} /></span>
        <span class="sl" title={t("src.stat.skippedHint")}>{t("src.stat.skipped")}</span>
      </div>
    </div>
  </div>
{/if}

<div class="modes" role="tablist" aria-label={t("src.modesLabel")} tabindex="-1" onkeydown={onTabKey}>
  {#each MODES as m (m.id)}
    <button
      id="tab-{m.id}"
      class="mode"
      class:on={mode === m.id}
      role="tab"
      aria-selected={mode === m.id}
      aria-controls="panel-{m.id}"
      tabindex={mode === m.id ? 0 : -1}
      onclick={() => (mode = m.id)}
    >
      <span class="mi"><Icon name={m.icon} size={20} /></span>
      <span class="mt">
        <span class="mtt">{t(m.title)}</span>
        <span class="badge" class:need={m.need} title={m.hint ? t(m.hint) : undefined}>
          {#if m.need}<Icon name="info" size={11} stroke={2.4} />{/if}{t(m.badge)}
        </span>
      </span>
      <span class="md">{t(m.desc)}</span>
    </button>
  {/each}
</div>

<div class="panel card" id="panel-{mode}" role="tabpanel" aria-labelledby="tab-{mode}">
  {#key mode}
  <div class="pane" in:fly={{ y: 6, duration: dur(220), easing: easeOut }}>
  {#if mode === "export"}
    <div class="cols">
      <div>
        <h3>{t("src.export.howTitle")}</h3>
        <ol class="guide">
          <li>
            {t("src.export.s1a")}
            <button class="linklike" onclick={() => api.openExternal("https://www.spotify.com/account/privacy/")}>
              {t("src.export.s1link")} <Icon name="external" size={13} />
            </button>
            {t("src.export.s1b")}
          </li>
          <li><Rich text={t("src.export.s2")} /></li>
          <li><Rich text={t("src.export.s3")} /></li>
          <li><Rich text={t("src.export.s4")} /></li>
        </ol>
      </div>
      <div class="drop">
        <div class="drop-ic"><Icon name="archive" size={26} stroke={1.6} /></div>
        <p class="dt">{t("src.export.pickTitle")}</p>
        <p class="dd muted">{t("src.export.pickNote")}</p>
        <div class="row">
          <button class="btn primary" disabled={loadingExport} onclick={() => loadExport(false)}>
            {#if loadingExport}<span class="spinner"></span> {t("src.export.reading")}{:else}<Icon name="file" size={16} /> {t("src.export.pickZip")}{/if}
          </button>
          <button class="btn" disabled={loadingExport} onclick={() => loadExport(true)}>
            <Icon name="folder" size={16} /> {t("src.export.pickFolder")}
          </button>
        </div>
      </div>
    </div>
  {:else if mode === "link"}
    <h3>{t("src.link.howTitle")}</h3>
    <p class="muted lead"><Rich text={t("src.link.lead")} /></p>
    <div class="limits">
      <Icon name="info" size={16} />
      <div>
        <Rich text={t("src.link.limits")} />
        <div class="ways">
          <button class="way" onclick={() => (mode = "export")}>
            <Icon name="archive" size={15} />
            <span><strong>{t("src.export.title")}</strong> · {t("src.link.wayExport")}</span>
          </button>
          <button class="way" onclick={() => (mode = "api")}>
            <Icon name="key" size={15} />
            <span><strong>{t("src.api.title")}</strong> · {t("src.link.wayApi")}</span>
          </button>
        </div>
      </div>
    </div>
    <form class="linkrow" onsubmit={addLinks}>
      <div class="inwrap">
        <Icon name="link" size={16} class="inicon" />
        <input
          class="input"
          bind:value={linkInput}
          placeholder="https://open.spotify.com/playlist/…"
          aria-label={t("src.link.inputLabel")}
          spellcheck="false"
          autocomplete="off"
        />
      </div>
      <button class="btn primary" type="submit" disabled={!linkInput.trim()}>
        <Icon name="plus" size={16} stroke={2.2} /> {t("common.add")}
      </button>
    </form>
    {#if links.length}
      <ul class="links">
        {#each links as l, i (l.url + i)}
          <li class="lk {l.state}" transition:slide={{ duration: dur(200), easing: easeOut }}>
            <span class="lkic">
              {#if l.state === "loading"}<span class="spinner"></span>
              {:else if l.state === "ok"}<span class="pop" in:fade={{ duration: dur(160) }}><Icon name="check" size={15} stroke={2.4} /></span>
              {:else}<span class="pop" in:fade={{ duration: dur(160) }}><Icon name="alert" size={15} /></span>{/if}
            </span>
            <div class="lkb">
              <div class="lkt">{l.state === "ok" ? l.name : l.url}</div>
              <div class="lks">
                {#if l.state === "loading"}{t("src.link.reading")}
                {:else if l.state === "ok"}{t("common.songs", { n: l.count ?? 0 })}
                {:else}{l.error}{/if}
              </div>
              {#if l.truncated}
                <div class="trunc">
                  <Icon name="alert" size={13} />
                  <span>
                    {l.total ? t("src.link.truncatedOf", { n: l.count ?? 0, total: l.total }) : t("src.link.truncated", { n: l.count ?? 0 })}
                    <button class="linklike" onclick={() => (mode = "export")}>{t("src.link.useExport")}</button>
                  </span>
                </div>
              {/if}
            </div>
            <button class="btn sm ghost" onclick={() => removeLink(i)} aria-label={t("src.link.remove")}>
              <Icon name="x" size={15} />
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty faint">{t("src.link.empty")}</p>
    {/if}
  {:else}
    <div class="warnbox">
      <Icon name="alert" size={18} />
      <div>
        <Rich text={t("src.api.premium")} />
        <button class="linklike" onclick={() => (mode = "export")}>{t("src.api.premiumAlt")}</button>
      </div>
    </div>
    {#if apiStatus?.loggedIn}
      <div class="apiok">
        <div class="avatar"><Icon name="user" size={18} /></div>
        <div>
          <div class="an">{apiStatus.displayName ?? t("src.api.account")}</div>
          <div class="muted small">{t("src.api.connectedAs", { id: (apiStatus.clientId ?? "").slice(0, 6) })}</div>
        </div>
        <div class="spacer"></div>
        <button class="btn primary" disabled={!!apiBusy} onclick={apiLoad}>
          {#if apiBusy === "load"}<span class="spinner"></span> {t("common.loading")}{:else}<Icon name="download" size={16} /> {t("src.api.load")}{/if}
        </button>
        <button class="btn ghost" disabled={!!apiBusy} onclick={apiLogout}>
          <Icon name="logout" size={16} /> {t("src.api.logout")}
        </button>
      </div>
    {:else}
      <ol class="guide api">
        <li>
          <button class="linklike" onclick={() => api.openExternal("https://developer.spotify.com/dashboard")}>
            {t("src.api.s1link")} <Icon name="external" size={13} />
          </button>
          <Rich text={t("src.api.s1")} />
        </li>
        <li>
          <Rich text={t("src.api.s2")} />
          <CopyField value={REDIRECT} />
        </li>
        <li><Rich text={t("src.api.s3")} /></li>
      </ol>
      <form class="linkrow" onsubmit={apiLogin}>
        <div class="inwrap">
          <Icon name="key" size={16} class="inicon" />
          <input
            class="input mono"
            bind:value={clientId}
            placeholder={t("src.api.clientIdPlaceholder")}
            aria-label="Spotify Client ID"
            spellcheck="false"
            autocomplete="off"
          />
        </div>
        <button class="btn primary" type="submit" disabled={!clientId.trim() || !!apiBusy}>
          {#if apiBusy === "login"}<span class="spinner"></span> {t("src.api.waiting")}{:else}{t("src.api.login")}{/if}
        </button>
      </form>
    {/if}
  {/if}
  </div>
  {/key}
</div>

<style>
  .summary {
    padding: 18px 20px;
    margin-bottom: 18px;
    background:
      linear-gradient(120deg, rgba(62, 212, 155, 0.08), rgba(79, 184, 232, 0.04) 50%, transparent),
      var(--surface);
  }
  .sum-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .sum-head h3 {
    font-size: 16px;
  }
  .sum-head p {
    font-size: 13px;
  }
  .okmark {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 11px;
    background: rgba(62, 212, 155, 0.14);
    color: var(--ok);
  }
  .spacer {
    flex: 1;
  }
  .stats {
    margin-top: 16px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(118px, 1fr));
    gap: 10px;
  }
  .stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.025);
    border: 1px solid var(--line);
    animation: rise var(--t-slow) var(--ease) both;
  }
  .stat:nth-child(2) {
    animation-delay: 40ms;
  }
  .stat:nth-child(3) {
    animation-delay: 80ms;
  }
  .stat:nth-child(4) {
    animation-delay: 120ms;
  }
  .stat:nth-child(5) {
    animation-delay: 160ms;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .sv {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 650;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  .sv.dim {
    color: var(--muted);
  }
  .sl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .modes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    margin-bottom: 14px;
  }
  .modes:focus {
    outline: none;
  }
  .mode {
    display: grid;
    grid-template-columns: auto 1fr;
    grid-template-rows: auto auto;
    column-gap: 12px;
    row-gap: 3px;
    align-items: center;
    text-align: left;
    padding: 14px 16px;
    border-radius: 16px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    cursor: pointer;
    box-shadow: var(--shadow);
    -webkit-tap-highlight-color: transparent;
    transition:
      border-color var(--t-fast) var(--ease),
      background-color var(--t-fast) var(--ease),
      box-shadow var(--t-slow) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .mode:hover {
    border-color: var(--line-2);
    background-color: var(--surface-2);
    transform: translateY(-1px);
    box-shadow: var(--shadow-lift);
  }
  .mode:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .mode.on {
    border: 1px solid transparent;
    background:
      linear-gradient(var(--surface-2), var(--surface-2)) padding-box,
      var(--grad) border-box;
    box-shadow:
      var(--shadow-lift),
      0 10px 30px -18px rgba(159, 140, 255, 0.7);
  }
  .mode.on:hover {
    transform: none;
  }
  .mi {
    grid-row: span 2;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-2);
    transition:
      background-color var(--t) var(--ease),
      color var(--t) var(--ease),
      transform var(--t-slow) var(--ease-spring);
  }
  .mode:hover .mi {
    transform: scale(1.05);
  }
  .mode.on .mi {
    background: var(--grad);
    color: #0b0d12;
  }
  .mt {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
    font-weight: 600;
    font-size: 14.5px;
    min-width: 0;
  }
  .mtt {
    white-space: nowrap;
  }
  .md {
    font-size: 12.5px;
    color: var(--muted);
    line-height: 1.35;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    white-space: nowrap;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid transparent;
    color: var(--ok);
    background: rgba(62, 212, 155, 0.12);
  }
  /* A requirement, not a perk: outlined and in the warning tone. */
  .badge.need {
    color: var(--warn);
    background: transparent;
    border-color: rgba(243, 182, 91, 0.4);
    letter-spacing: 0.02em;
    text-transform: none;
    cursor: help;
  }

  .panel {
    padding: 24px;
  }
  .panel h3 {
    font-size: 16px;
    margin-bottom: 12px;
  }
  .lead {
    margin: -4px 0 16px;
    max-width: 640px;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 28px;
    align-items: stretch;
  }
  .guide {
    list-style: none;
    counter-reset: g;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .guide li {
    counter-increment: g;
    position: relative;
    padding-left: 38px;
    color: var(--text-2);
    line-height: 1.55;
  }
  .guide li::before {
    content: counter(g);
    position: absolute;
    left: 0;
    top: -1px;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--line-2);
  }
  .guide :global(strong) {
    color: var(--text);
    font-weight: 600;
  }
  .guide.api {
    margin: 18px 0 20px;
  }
  .linklike {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    font-weight: 600;
    color: var(--a2);
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: rgba(79, 184, 232, 0.35);
    text-underline-offset: 3px;
  }
  .linklike:hover {
    text-decoration-color: currentColor;
  }

  .drop {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 6px;
    padding: 28px 20px;
    border-radius: 16px;
    border: 1.5px dashed rgba(255, 255, 255, 0.14);
    background:
      radial-gradient(240px 140px at 50% 0%, rgba(159, 140, 255, 0.1), transparent 70%),
      rgba(255, 255, 255, 0.015);
    transition:
      border-color var(--t-slow) var(--ease),
      background-color var(--t-slow) var(--ease);
  }
  .drop:hover {
    border-color: rgba(169, 155, 255, 0.35);
    background-color: rgba(159, 140, 255, 0.03);
  }
  .drop-ic {
    transition: transform var(--t-slow) var(--ease-spring);
  }
  .drop:hover .drop-ic {
    transform: translateY(-2px) scale(1.04);
  }
  .drop-ic {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 18px;
    margin-bottom: 6px;
    background: var(--grad-soft);
    border: 1px solid var(--line-2);
  }
  .dt {
    font-weight: 600;
  }
  .dd {
    font-size: 12.5px;
    margin-bottom: 12px;
  }
  .row {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    justify-content: center;
  }

  .linkrow {
    display: flex;
    gap: 10px;
  }
  .inwrap {
    position: relative;
    flex: 1;
  }
  .inwrap :global(.inicon) {
    position: absolute;
    left: 12px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--faint);
    pointer-events: none;
  }
  .inwrap .input {
    padding-left: 38px;
  }
  .links {
    list-style: none;
    margin: 16px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .lk {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.02);
  }
  .pop {
    display: grid;
    place-items: center;
    animation: pop var(--t-slow) var(--ease-spring);
  }
  @keyframes pop {
    from {
      transform: scale(0.5);
    }
  }
  .lkic {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.05);
    color: var(--muted);
  }
  .lk.ok .lkic {
    color: var(--ok);
    background: rgba(62, 212, 155, 0.12);
  }
  .lk.error .lkic {
    color: var(--bad);
    background: rgba(242, 97, 122, 0.12);
  }
  .lkb {
    flex: 1;
    min-width: 0;
  }
  .lkt {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lks {
    font-size: 12.5px;
    color: var(--muted);
  }
  .lk.error .lks {
    color: #ff9fb0;
  }
  .trunc {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin-top: 4px;
    font-size: 12.5px;
    color: #f8d9a6;
  }
  .trunc :global(svg) {
    color: var(--warn);
    margin-top: 3px;
    flex: none;
  }
  .trunc .linklike {
    color: #ffe2b3;
    font-size: inherit;
  }
  .limits {
    display: flex;
    gap: 10px;
    margin: 4px 0 16px;
    padding: 12px 14px;
    border-radius: 12px;
    font-size: 13px;
    color: var(--text-2);
    background: rgba(108, 184, 240, 0.06);
    border: 1px solid rgba(108, 184, 240, 0.2);
  }
  .limits > :global(svg) {
    color: var(--info);
    margin-top: 2px;
    flex: none;
  }
  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
  .way {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 7px 11px;
    border-radius: 9px;
    border: 1px solid var(--line-2);
    background: rgba(255, 255, 255, 0.03);
    color: var(--text-2);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .way {
    transition:
      background-color var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .way:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .way:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.06);
  }
  .way strong {
    color: var(--text);
    font-weight: 600;
  }
  .empty {
    margin-top: 16px;
    font-size: 13px;
  }

  .warnbox {
    display: flex;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 12px;
    color: #f8d9a6;
    background: rgba(243, 182, 91, 0.08);
    border: 1px solid rgba(243, 182, 91, 0.22);
    font-size: 13.5px;
  }
  .warnbox :global(svg) {
    color: var(--warn);
    margin-top: 1px;
    flex: none;
  }
  .warnbox :global(strong) {
    color: #ffe2b3;
  }
  .warnbox .linklike {
    color: #ffe2b3;
    text-decoration-color: rgba(255, 226, 179, 0.4);
  }
  .apiok {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 18px;
    padding: 14px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.02);
    flex-wrap: wrap;
  }
  .avatar {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--grad-soft);
    border: 1px solid var(--line-2);
  }
  .an {
    font-weight: 600;
  }
  .small {
    font-size: 12.5px;
  }

  @media (max-width: 1060px) {
    .cols {
      grid-template-columns: 1fr;
    }
    .md {
      display: none;
    }
    .mt {
      flex-direction: column;
      align-items: flex-start;
      gap: 3px;
    }
    .mode {
      grid-template-rows: auto;
    }
    .mi {
      grid-row: auto;
      width: 34px;
      height: 34px;
    }
  }
</style>
