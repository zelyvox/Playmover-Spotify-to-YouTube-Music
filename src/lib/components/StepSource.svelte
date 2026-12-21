<script lang="ts">
  import { onMount } from "svelte";
  import { fade, fly, slide } from "svelte/transition";
  import { dur, easeOut, T } from "$lib/motion.svelte";
  import Num from "./Num.svelte";
  import { app, errMessage, type SourceKind } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import type { SpotifyApiStatus, SpotifyWebAccount } from "$lib/types";
  import Icon, { type IconName } from "./Icon.svelte";
  import CopyField from "./CopyField.svelte";
  import Rich from "./Rich.svelte";

  type Mode = "export" | "link" | "web";
  // `need` marks a badge that states a requirement (not a quality of the method);
  // `rec` the recommended way.
  const MODES: { id: Mode; icon: IconName; title: Key; desc: Key; badge: Key; hint?: Key; need?: boolean; rec?: boolean }[] = [
    { id: "web", icon: "user", title: "src.web.title", desc: "src.web.desc", badge: "src.web.badge", rec: true },
    { id: "export", icon: "archive", title: "src.export.title", desc: "src.export.desc", badge: "src.export.badge" },
    { id: "link", icon: "link", title: "src.link.title", desc: "src.link.desc", badge: "src.link.badge" },
  ];

  let mode = $state<Mode>("web");
  let loadingExport = $state(false);
  // Once a library is loaded the source options fold away behind a text
  // button. Links stay open: people add several, one after another.
  let showModes = $state(false);

  function loaded(lib: { liked: unknown[]; playlists: unknown[] }) {
    showModes = false;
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

  // --- web player sign-in ---
  let webAccount = $state<SpotifyWebAccount | null>(null);
  let webBusy = $state<"" | "login" | "load" | "logout">("");
  // Set once the window reports a signed-in session (it then reads a few pages).
  let webLearning = $state(false);
  // The developer-app way lives under "Advanced" in the same panel.
  let showApi = $state(false);

  async function webLogin() {
    webBusy = "login";
    webLearning = false;
    const off = await api.onSpotifyWebStage((s) => (webLearning = s === "learning"));
    try {
      webAccount = await api.spotifyWebLogin();
    } catch (e) {
      off();
      const kind = e && typeof e === "object" && "kind" in e ? String(e.kind) : "";
      if (kind !== "cancelled") app.error(e, t("src.web.loginError"));
      webBusy = "";
      return;
    }
    off();
    // Straight on to the library: signing in is the whole step.
    await webLoad();
  }
  async function webCancel() {
    try {
      await api.spotifyWebCancel();
    } catch (e) {
      app.error(e);
    }
    webBusy = "";
  }
  async function webLoad() {
    webBusy = "load";
    try {
      const lib = await api.spotifyWebLoad();
      app.setLibrary(lib, "web");
      loaded(lib);
    } catch (e) {
      // Signed out on Spotify's side: the app no longer holds a session.
      if (api.toAppError(e).kind === "auth") webAccount = null;
      app.error(e, t("src.web.loadError"));
    } finally {
      webBusy = "";
    }
  }
  async function webLogout() {
    webBusy = "logout";
    try {
      await api.spotifyWebLogout();
      webAccount = null;
    } catch (e) {
      app.error(e, t("src.web.logoutError"));
    } finally {
      webBusy = "";
    }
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
      if (apiStatus.loggedIn) showApi = true;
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
  const canFold = $derived(!!lib && app.source !== "link");
  const modesOpen = $derived(!canFold || showModes);
  const SOURCE_LABEL: Record<Exclude<SourceKind, "">, Key> = {
    export: "src.export.title",
    link: "src.link.title",
    api: "src.api.title",
    web: "src.web.title",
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
  <div class={["summary card", { folds: canFold }]} transition:slide={{ duration: dur(240), easing: easeOut }}>
    <div class="sum-head">
      <div class="okmark"><Icon name="check" size={16} stroke={2.6} /></div>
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

{#if canFold}
  <button class="btn sm ghost other" aria-expanded={modesOpen} aria-controls="source-modes" onclick={() => (showModes = !showModes)}>
    <span class={["chev", { up: modesOpen }]}><Icon name="chevronDown" size={14} /></span>
    {modesOpen ? t("src.hideSources") : t("src.otherSource")}
  </button>
{/if}

{#if modesOpen}
<div id="source-modes" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
<div class="modes" role="tablist" aria-label={t("src.modesLabel")} tabindex="-1" onkeydown={onTabKey}>
  {#each MODES as m (m.id)}
    <button
      id="tab-{m.id}"
      class={["mode", { on: mode === m.id }]}
      role="tab"
      aria-selected={mode === m.id}
      aria-controls="panel-{m.id}"
      tabindex={mode === m.id ? 0 : -1}
      onclick={() => (mode = m.id)}
    >
      <span class="mi"><Icon name={m.icon} size={18} /></span>
      <span class="mt">
        <span class="mtt">{t(m.title)}</span>
        <span class={["badge", { need: m.need, rec: m.rec }]} title={m.hint ? t(m.hint) : undefined}>
          {#if m.need}<Icon name="info" size={11} stroke={2.4} />{/if}{t(m.badge)}
        </span>
      </span>
      <span class="sr-only">{t(m.desc)}</span>
    </button>
  {/each}
</div>

<div class="panel" id="panel-{mode}" role="tabpanel" aria-labelledby="tab-{mode}">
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
        <div class="drop-ic"><Icon name="archive" size={22} stroke={1.6} /></div>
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
          <button class="way" onclick={() => (mode = "web")}>
            <Icon name="user" size={15} />
            <span><strong>{t("src.web.title")}</strong> · {t("src.link.wayWeb")}</span>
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
    {#if webAccount}
      <div class="apiok first">
        <div class="avatar"><Icon name="user" size={18} /></div>
        <div>
          <div class="an">{webAccount.displayName ?? t("src.web.account")}</div>
          <div class="muted small">{t("src.web.connected")}</div>
        </div>
        <div class="spacer"></div>
        <button class="btn primary" disabled={!!webBusy} onclick={webLoad}>
          {#if webBusy === "load"}<span class="spinner"></span> {t("common.loading")}{:else}<Icon name="download" size={16} /> {t("src.web.reload")}{/if}
        </button>
        <button class="btn ghost" disabled={!!webBusy} onclick={webLogout}>
          <Icon name="logout" size={16} /> {t("src.web.logout")}
        </button>
      </div>
      {#if webBusy === "load"}
        <p class="muted small reading" role="status">{t("src.web.reading")}</p>
      {/if}
    {:else}
      <h3>{t("src.web.howTitle")}</h3>
      <p class="muted lead"><Rich text={t("src.web.lead")} /></p>
      {#if webBusy === "login"}
        <div class="waiting" role="status">
          <span class="spinner"></span>
          <span>{t(webLearning ? "src.web.learning" : "src.web.waiting")}</span>
          {#if !webLearning}<button class="btn sm" onclick={webCancel}>{t("common.cancel")}</button>{/if}
        </div>
      {:else}
        <button class="btn primary" onclick={webLogin}>
          <Icon name="user" size={17} />
          {t("src.web.login")}
        </button>
      {/if}
    {/if}
    <div class="note">
      <Icon name="shield" size={16} />
      <p><Rich text={t("src.web.note")} /></p>
    </div>
    <div class="warnbox">
      <Icon name="info" size={18} />
      <div>
        <Rich text={t("src.web.trial")} />
        <button class="linklike" onclick={() => (mode = "export")}>{t("src.web.trialAlt")}</button>
      </div>
    </div>

    <button class="btn sm ghost other adv" aria-expanded={showApi} aria-controls="api-way" onclick={() => (showApi = !showApi)}>
      <span class={["chev", { up: showApi }]}><Icon name="chevronDown" size={14} /></span>
      {t("src.web.advanced")}
    </button>
    {#if showApi}
    <div id="api-way" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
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
    </div>
    {/if}
  {/if}
  </div>
  {/key}
</div>
</div>
{/if}

<style>
  .summary {
    padding: var(--s4) var(--s5);
    margin-bottom: var(--s6);
  }
  .summary.folds {
    margin-bottom: var(--s3);
  }
  .other {
    margin: 0 0 var(--s6) calc(-1 * var(--s2));
  }
  .chev {
    display: grid;
    transition: transform var(--t) var(--ease);
  }
  .chev.up {
    transform: rotate(180deg);
  }
  .sum-head {
    display: flex;
    align-items: center;
    gap: var(--s3);
  }
  .sum-head h3 {
    font-size: var(--fs-lg);
  }
  .sum-head p {
    font-size: var(--fs-sm);
  }
  .okmark {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--ok-soft);
    color: var(--ok);
  }
  .spacer {
    flex: 1;
  }
  .stats {
    margin-top: var(--s4);
    padding-top: var(--s4);
    border-top: 1px solid var(--line);
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(112px, 1fr));
    gap: var(--s4);
  }
  .stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
    animation: rise var(--t-slow) var(--ease) both;
  }
  .stat:nth-child(2) {
    animation-delay: 30ms;
  }
  .stat:nth-child(3) {
    animation-delay: 60ms;
  }
  .stat:nth-child(4) {
    animation-delay: 90ms;
  }
  .stat:nth-child(5) {
    animation-delay: 120ms;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .sv {
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    line-height: 28px;
    font-weight: 600;
    letter-spacing: -0.01em;
    font-variant-numeric: tabular-nums;
  }
  .sv.dim {
    color: var(--muted);
  }
  .sl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-sm);
    color: var(--muted);
  }

  .modes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--s3);
    margin-bottom: var(--s6);
  }
  .modes:focus {
    outline: none;
  }
  /* Three compact cards in one row of the ~750px column. The longer
     description stays for screen readers; the badge carries the gist. */
  .mode {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: var(--s3);
    align-items: center;
    text-align: left;
    padding: var(--s3) var(--s4);
    border-radius: var(--r-lg);
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition:
      border-color var(--t-fast) var(--ease-soft),
      background-color var(--t-fast) var(--ease-soft),
      box-shadow var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .mode:hover {
    border-color: var(--line-2);
  }
  .mode:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .mode.on {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .mi {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
    transition:
      background-color var(--t) var(--ease),
      color var(--t) var(--ease);
  }
  .mode.on .mi {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .mt {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    font-weight: 600;
    font-size: var(--fs-md);
    min-width: 0;
  }
  .mtt {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--fs-xs);
    font-weight: 500;
    white-space: nowrap;
    color: var(--muted);
  }
  .badge.rec {
    color: var(--accent);
  }
  /* A requirement, not a perk: in the warning tone. */
  .badge.need {
    color: var(--warn);
    cursor: help;
  }

  .panel h3 {
    font-size: var(--fs-lg);
    margin-bottom: var(--s3);
  }
  .lead {
    margin: calc(-1 * var(--s1)) 0 var(--s4);
    max-width: 640px;
  }
  /* Guide first, drop zone under it: one vertical reading line. */
  .cols {
    display: flex;
    flex-direction: column;
    gap: var(--s6);
  }
  .guide {
    list-style: none;
    counter-reset: g;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  .guide li {
    counter-increment: g;
    position: relative;
    padding-left: var(--s8);
    color: var(--text-2);
    line-height: 1.55;
  }
  .guide li::before {
    content: counter(g);
    position: absolute;
    left: 0;
    top: 1px;
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: var(--fs-xs);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .guide :global(strong) {
    color: var(--text);
    font-weight: 600;
  }
  .guide.api {
    margin: var(--s5) 0;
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
    color: var(--accent);
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: var(--accent-line);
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
    gap: var(--s1);
    padding: var(--s8) var(--s5);
    border-radius: var(--r-lg);
    border: 1.5px dashed var(--line-2);
    background: var(--surface);
    transition: border-color var(--t) var(--ease-soft);
  }
  .drop:hover {
    border-color: var(--accent-line);
  }
  .drop-ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r-lg);
    margin-bottom: var(--s2);
    background: var(--bg-2);
    color: var(--muted);
  }
  .dt {
    font-weight: 600;
  }
  .dd {
    font-size: var(--fs-sm);
    margin-bottom: var(--s4);
  }
  .row {
    display: flex;
    gap: var(--s2);
    flex-wrap: wrap;
    justify-content: center;
  }

  .linkrow {
    display: flex;
    gap: var(--s2);
  }
  .inwrap {
    position: relative;
    flex: 1;
  }
  .inwrap :global(.inicon) {
    position: absolute;
    left: var(--s3);
    top: 50%;
    transform: translateY(-50%);
    color: var(--faint);
    pointer-events: none;
  }
  .inwrap .input {
    padding-left: 36px;
  }
  .links {
    list-style: none;
    margin: var(--s4) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .lk {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 10px var(--s3);
  }
  .lk + .lk {
    border-top: 1px solid var(--line);
  }
  .pop {
    display: grid;
    place-items: center;
    animation: pop var(--t) var(--ease);
  }
  @keyframes pop {
    from {
      transform: scale(0.6);
      opacity: 0;
    }
  }
  .lkic {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--bg-2);
    color: var(--muted);
  }
  .lk.ok .lkic {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .lk.error .lkic {
    color: var(--bad);
    background: var(--bad-soft);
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
    font-size: var(--fs-sm);
    color: var(--muted);
  }
  .lk.error .lks {
    color: var(--bad);
  }
  .trunc {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin-top: var(--s1);
    font-size: var(--fs-sm);
    color: var(--warn);
  }
  .trunc :global(svg) {
    margin-top: 3px;
    flex: none;
  }
  .trunc .linklike {
    color: var(--warn);
    font-size: inherit;
  }
  .limits {
    display: flex;
    gap: 10px;
    margin: var(--s1) 0 var(--s4);
    padding: var(--s3) var(--s4);
    border-radius: var(--r);
    font-size: var(--fs-sm);
    color: var(--text-2);
    background: var(--info-soft);
  }
  .limits > :global(svg) {
    color: var(--info);
    margin-top: 2px;
    flex: none;
  }
  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
    margin-top: 10px;
  }
  .way {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
    height: 28px;
    padding: 0 10px;
    border-radius: var(--r-sm);
    border: 1px solid var(--line-2);
    background: var(--surface);
    color: var(--text-2);
    font: inherit;
    font-size: var(--fs-sm);
    cursor: pointer;
    transition:
      background-color var(--t-fast) var(--ease-soft),
      color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .way:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .way:hover {
    color: var(--text);
    background: var(--surface-2);
  }
  .way strong {
    color: var(--text);
    font-weight: 600;
  }
  .empty {
    margin-top: var(--s4);
    font-size: var(--fs-sm);
  }

  .waiting {
    display: inline-flex;
    align-items: center;
    gap: var(--s3);
    height: 40px;
    padding: 0 var(--s1) 0 var(--s4);
    border-radius: var(--r);
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--text-2);
  }
  .note {
    display: flex;
    gap: var(--s3);
    margin: var(--s5) 0 var(--s4);
    color: var(--muted);
    font-size: var(--fs-sm);
    max-width: 640px;
  }
  .note :global(svg) {
    color: var(--faint);
    flex: none;
    margin-top: 2px;
  }
  .note :global(strong) {
    color: var(--text-2);
  }
  .apiok.first {
    margin-top: 0;
  }
  .reading {
    margin-top: var(--s3);
  }
  .adv {
    margin: var(--s5) 0 var(--s3) calc(-1 * var(--s2));
  }
  #api-way {
    overflow: hidden;
  }
  .warnbox {
    display: flex;
    gap: var(--s3);
    padding: var(--s3) var(--s4);
    border-radius: var(--r);
    color: var(--text-2);
    background: var(--warn-soft);
    font-size: var(--fs-sm);
  }
  .warnbox :global(svg) {
    color: var(--warn);
    margin-top: 1px;
    flex: none;
  }
  .warnbox :global(strong) {
    color: var(--text);
  }
  .warnbox .linklike {
    color: var(--warn);
    text-decoration-color: currentColor;
  }
  .apiok {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: var(--s5);
    padding: var(--s3) var(--s4);
    border-radius: var(--r-lg);
    border: 1px solid var(--line);
    background: var(--surface);
    flex-wrap: wrap;
  }
  .avatar {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--bg-2);
    color: var(--muted);
  }
  .an {
    font-weight: 600;
  }
  .small {
    font-size: var(--fs-sm);
  }

</style>
