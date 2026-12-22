<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fade, fly, slide } from "svelte/transition";
  import { fx } from "$lib/fx.svelte";
  import Eq from "./Eq.svelte";
  import { dur, easeOut, motion, T } from "$lib/motion.svelte";
  import Num from "./Num.svelte";
  import { app, errMessage, type SourceKind } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import type { SpotifyApiStatus, SpotifyWebAccount } from "$lib/types";
  import Icon, { type IconName } from "./Icon.svelte";
  import CopyField from "./CopyField.svelte";
  import Rich from "./Rich.svelte";
  import JourneyHero from "./JourneyHero.svelte";
  import SourceArt from "./SourceArt.svelte";

  type Mode = "export" | "link" | "web";
  // `need` marks a badge that states a requirement (not a quality of the method);
  // `rec` the recommended way.
  const MODES: { id: Mode; icon: IconName; title: Key; desc: Key; badge: Key; hint?: Key; need?: boolean; rec?: boolean }[] = [
    { id: "web", icon: "user", title: "src.web.title", desc: "src.web.desc", badge: "src.web.badge", rec: true },
    { id: "export", icon: "archive", title: "src.export.title", desc: "src.export.desc", badge: "src.export.badge" },
    { id: "link", icon: "link", title: "src.link.title", desc: "src.link.desc", badge: "src.link.badge" },
  ];

  let mode = $state<Mode>(app.sourceRequest ?? "web");
  // The card under the pointer plays its illustration once.
  let hovered = $state<Mode | "">("");
  // The two notes under the sign-in panel, folded into chips.
  let showPrivacy = $state(false);
  let showTrial = $state(false);

  /** Choose a way; a new choice answers with a small burst from its card. */
  function pick(id: Mode, el?: Element | null) {
    if (id === mode) return;
    mode = id;
    if (!motion.reduced) fx.burst("ok", el ?? document.getElementById(`tab-${id}`), 8);
  }
  let loadingExport = $state(false);
  // Once a library is loaded the source options fold away behind a text
  // button. Links stay open: people add several, one after another.
  let showModes = $state(app.sourceRequest !== null);
  onMount(() => {
    if (!app.sourceRequest) return;
    app.sourceRequest = null;
    void tick().then(() => document.getElementById(`tab-${mode}`)?.focus());
  });

  let tilesEl: HTMLElement | undefined = $state();

  function loaded(lib: { liked: unknown[]; playlists: unknown[] }) {
    showModes = false;
    app.toast("success", t("src.loaded.toast"), t("src.loaded.toastBody", { liked: lib.liked.length, lists: lib.playlists.length }));
    // The library arrives with a burst of music from its summary tiles
    // (rendered on the next tick; the window centre if they are not there).
    void tick().then(() => fx.burst("load", tilesEl));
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
  // After sign-in the app reads the library for a while: show it big, not as
  // a footnote (operator: the small "Loading…" was easy to miss).
  const webWorking = $derived(webBusy === "load" || (webBusy === "login" && webLearning));
  $effect(() => {
    fx.busy = webWorking || app.matching || app.transferring;
  });
  function intoView(node: HTMLElement) {
    requestAnimationFrame(() => node.scrollIntoView({ block: "nearest", behavior: motion.reduced ? "auto" : "smooth" }));
  }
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
  const listTracks = $derived(lib ? lib.playlists.reduce((n, p) => n + p.tracks.length, 0) : 0);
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
    if (e.key === "ArrowRight" || e.key === "ArrowDown") n = (idx + 1) % MODES.length;
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") n = (idx - 1 + MODES.length) % MODES.length;
    else return;
    e.preventDefault();
    const el = document.getElementById(`tab-${MODES[n].id}`);
    pick(MODES[n].id, el);
    el?.focus();
  }
</script>

{#if !lib}
  <div class="enter" style:--delay="0ms" out:slide={{ duration: dur(T.med), easing: easeOut }}>
    <JourneyHero />
  </div>
{/if}

{#snippet busyCard()}
  <div class="busy" role="status" aria-live="polite" {@attach intoView} transition:slide={{ duration: dur(T.slow), easing: easeOut }}>
    <span class="bvin" aria-hidden="true"><span class="spinner"></span></span>
    <div class="btx">
      <span class="btt">{t(webBusy === "load" ? "src.busy.reading" : "src.busy.learning")}</span>
      <span class="bsb">{t("src.busy.sub")}</span>
      <span class="bbar" aria-hidden="true"><span></span></span>
    </div>
    <span class="beq" aria-hidden="true"><Eq active size={26} bars={5} color="var(--accent)" /></span>
  </div>
{/snippet}

{#if lib}
  <section class="ready" transition:slide={{ duration: dur(240), easing: easeOut }}>
    <div class="ready-head">
      <span class="okmark"><Icon name="check" size={13} stroke={2.8} /></span>
      <h3>{t("src.ready")}</h3>
      <span class="muted src-name">{t("src.readySource", { source: app.source ? t(SOURCE_LABEL[app.source]) : "" })}</span>
      <div class="spacer"></div>
      {#if app.listening}
        <button class="btn sm" onclick={() => (app.view = "report")}>
          <Icon name="chart" size={15} /> {t("nav.report")}
        </button>
      {/if}
      {#if canFold}
        <button class="btn sm" aria-expanded={modesOpen} aria-controls="source-modes" onclick={() => (showModes = !showModes)}>
          <span class={["chev", { up: modesOpen }]}><Icon name="chevronDown" size={14} /></span>
          {modesOpen ? t("src.hideSources") : t("src.otherSource")}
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
    <div class="tiles" bind:this={tilesEl}>
      <div class="tile">
        <span class="tl1"><span class="dot" style:background="var(--c1)"></span>{t("src.tile.liked")}</span>
        <span class="big"><Num value={lib.liked.length} /></span>
        <span class="tl3">{t("src.stat.liked")}</span>
      </div>
      <div class="tile">
        <span class="tl1"><span class="dot" style:background="var(--c2)"></span>{t("src.tile.playlists")}</span>
        <span class="big"><Num value={lib.playlists.length} /></span>
        <span class="tl3">{t("src.tile.listsSub", { n: listTracks })}</span>
      </div>
      {#if lib.albums?.length}
        <div class="tile">
          <span class="tl1"><span class="dot" style:background="var(--c3)"></span>{t("src.tile.albums")}</span>
          <span class="big"><Num value={lib.albums.length} /></span>
          <span class="tl3">{t("src.stat.albums")}</span>
        </div>
      {/if}
      <div class="tile">
        <span class="tl1"><span class="dot" style:background="var(--c4)"></span>{t("src.tile.total")}</span>
        <span class="big"><Num value={app.trackTotal} /></span>
        <span class="tl3">{t("src.stat.total")}</span>
      </div>
      <div class="tile" title={t("src.stat.skippedHint")}>
        <span class="tl1"><span class="dot dim"></span>{t("src.tile.skipped")}</span>
        <span class="big dim"><Num value={lib.skipped} /></span>
        <span class="tl3">{t("src.tile.skippedSub")}</span>
      </div>
    </div>
    <!-- The way on, big enough to see (operator: the status-bar button alone was missed). -->
    <div class="nextcard">
      <span class="nic"><Icon name="music" size={20} /></span>
      <div class="ntx">
        <span class="nt">{t("src.next.title")}</span>
        <span class="nd">{t("src.next.body")}</span>
      </div>
      <button class="btn primary lg" onclick={() => app.go(1)}>
        {t("next.source")}
        <Icon name="arrowRight" size={16} stroke={2.2} />
      </button>
    </div>
  </section>
{/if}

{#if modesOpen}
<div id="source-modes" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
<h3 class="gtitle" id="modes-title">{t("src.modesLabel")}</h3>
<div
  class="modes"
  role="tablist"
  aria-label={t("src.modesLabel")}
  aria-orientation="horizontal"
  tabindex="-1"
  onkeydown={onTabKey}
>
  {#each MODES as m, i (m.id)}
    <button
      id="tab-{m.id}"
      class={["scard", "enter", { on: mode === m.id }]}
      style:--delay="{80 + i * 60}ms"
      role="tab"
      aria-selected={mode === m.id}
      aria-controls="panel-{m.id}"
      tabindex={mode === m.id ? 0 : -1}
      onclick={(e) => pick(m.id, e.currentTarget)}
      onpointerenter={() => (hovered = m.id)}
      onpointerleave={() => (hovered = "")}
    >
      <SourceArt kind={m.id} play={mode === m.id ? "loop" : hovered === m.id ? "once" : "rest"} />
      <span class="tick" aria-hidden="true"><Icon name="check" size={12} stroke={3} /></span>
      <span class="meta">
        <span class="thead">
          <span class="tt">{t(m.title)}</span>
          <span class={["pill", m.rec ? "info" : m.need ? "warn" : "neutral"]} title={m.hint ? t(m.hint) : undefined}>{t(m.badge)}</span>
        </span>
        <span class="td">{t(m.desc)}</span>
      </span>
    </button>
  {/each}
</div>

<div class="panel enter" style:--delay="280ms" id="panel-{mode}" role="tabpanel" aria-labelledby="tab-{mode}">
  {#key mode}
  <div class="pane" in:fly={{ y: 6, duration: dur(220), easing: easeOut }}>
  {#if mode === "export"}
    <div class="group">
      <div class="srow">
        <span class="ic"><Icon name="archive" size={18} /></span>
        <span class="txt">
          <span class="tt">{t("src.export.pickTitle")}</span>
          <span class="td">{t("src.export.pickNote")}</span>
        </span>
        <div class="ctl">
          <button class="btn" disabled={loadingExport} onclick={() => loadExport(true)}>
            <Icon name="folder" size={16} /> {t("src.export.pickFolder")}
          </button>
          <button class="btn primary" disabled={loadingExport} onclick={() => loadExport(false)}>
            {#if loadingExport}<span class="spinner"></span> {t("src.export.reading")}{:else}<Icon name="file" size={16} /> {t("src.export.pickZip")}{/if}
          </button>
        </div>
      </div>
      <div class="srow tall">
        <span class="ic"><Icon name="list" size={18} /></span>
        <div class="txt">
          <span class="tt">{t("src.export.howTitle")}</span>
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
      </div>
    </div>
  {:else if mode === "link"}
    <div class="ibar info">
      <Icon name="info" size={16} />
      <div class="ib">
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
    <div class="group">
      <div class="srow tall">
        <span class="ic"><Icon name="link" size={18} /></span>
        <div class="txt">
          <span class="tt">{t("src.link.howTitle")}</span>
          <span class="td"><Rich text={t("src.link.lead")} /></span>
          <form class="linkrow" onsubmit={addLinks}>
            <input
              class="input"
              bind:value={linkInput}
              placeholder="https://open.spotify.com/playlist/…"
              aria-label={t("src.link.inputLabel")}
              spellcheck="false"
              autocomplete="off"
            />
            <button class="btn primary" type="submit" disabled={!linkInput.trim()}>
              <Icon name="plus" size={16} stroke={2.2} /> {t("common.add")}
            </button>
          </form>
        </div>
      </div>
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
    </div>
  {:else}
    <div class="group">
      {#if webAccount}
        <div class="srow">
          <span class="avatar"><Icon name="user" size={16} /></span>
          <span class="txt">
            <span class="tt">{webAccount.displayName ?? t("src.web.account")}</span>
            <span class="td">{t("src.web.title")}</span>
          </span>
          <div class="ctl">
            <span class="pill ok">{t("src.web.connected")}</span>
            <button class="btn ghost" disabled={!!webBusy} onclick={webLogout}>
              <Icon name="logout" size={16} /> {t("src.web.logout")}
            </button>
            <button class="btn primary" disabled={!!webBusy} onclick={webLoad}>
              {#if webBusy === "load"}<span class="spinner"></span> {t("common.loading")}{:else}<Icon name="download" size={16} /> {t("src.web.reload")}{/if}
            </button>
          </div>
        </div>
        {#if webWorking}{@render busyCard()}{/if}
      {:else}
        <div class="srow">
          <span class="ic"><Icon name="user" size={18} /></span>
          <span class="txt">
            <span class="tt">{t("src.web.howTitle")}</span>
            <span class="td"><Rich text={t("src.web.lead")} /></span>
          </span>
          {#if webBusy !== "login"}
            <div class="ctl">
              <button class={["btn primary", { breathe: !webBusy }]} onclick={webLogin}>
                <Icon name="user" size={16} />
                {t("src.web.login")}
              </button>
            </div>
          {/if}
        </div>
        {#if webWorking}
          {@render busyCard()}
        {:else if webBusy === "login"}
          <div class="srow status" role="status" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
            <span class="ic"><span class="spinner"></span></span>
            <span class="td">{t(webLearning ? "src.web.learning" : "src.web.waiting")}</span>
            {#if !webLearning}<div class="ctl"><button class="btn sm" onclick={webCancel}>{t("common.cancel")}</button></div>{/if}
          </div>
        {/if}
      {/if}
    </div>

    <!-- The privacy note and the "unofficial" warning, as chips that open in place. -->
    <div class="chips">
      <button class={["chip", "neutral", { open: showPrivacy }]} aria-expanded={showPrivacy} aria-controls="note-privacy" onclick={() => (showPrivacy = !showPrivacy)}>
        <Icon name="shield" size={14} />
        {t("src.chip.privacy")}
        <span class={["chev", { up: showPrivacy }]}><Icon name="chevronDown" size={13} /></span>
      </button>
      <button class={["chip", "warn", { open: showTrial }]} aria-expanded={showTrial} aria-controls="note-trial" onclick={() => (showTrial = !showTrial)}>
        <Icon name="info" size={14} />
        {t("src.chip.unofficial")}
        <span class={["chev", { up: showTrial }]}><Icon name="chevronDown" size={13} /></span>
      </button>
    </div>
    <div id="note-privacy">
      {#if showPrivacy}
        <div class="ibar neutral fold" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
          <Icon name="shield" size={16} />
          <div class="ib"><strong>{t("src.web.noteTitle")}</strong> <Rich text={t("src.web.note")} /></div>
        </div>
      {/if}
    </div>
    <div id="note-trial">
      {#if showTrial}
        <div class="ibar warn fold" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
          <Icon name="info" size={16} />
          <div class="ib">
            <Rich text={t("src.web.trial")} />
            <button class="linklike" onclick={() => (mode = "export")}>{t("src.web.trialAlt")}</button>
          </div>
        </div>
      {/if}
    </div>

    <div class="group exp">
      <button class="srow exp-head" aria-expanded={showApi} aria-controls="api-way" onclick={() => (showApi = !showApi)}>
        <span class="ic"><Icon name="key" size={18} /></span>
        <span class="txt">
          <span class="tt">{t("src.web.advanced")}</span>
          <span class="td">{t("src.api.desc")}</span>
        </span>
        <span class={["chev", { up: showApi }]}><Icon name="chevronDown" size={16} /></span>
      </button>
      {#if showApi}
        <div id="api-way" class="exp-body" transition:slide={{ duration: dur(T.med), easing: easeOut }}>
          <div class="ibar warn">
            <Icon name="alert" size={16} />
            <div class="ib">
              <Rich text={t("src.api.premium")} />
              <button class="linklike" onclick={() => (mode = "export")}>{t("src.api.premiumAlt")}</button>
            </div>
          </div>
          {#if apiStatus?.loggedIn}
            <div class="srow inset">
              <span class="avatar"><Icon name="user" size={16} /></span>
              <span class="txt">
                <span class="tt">{apiStatus.displayName ?? t("src.api.account")}</span>
                <span class="td">{t("src.api.connectedAs", { id: (apiStatus.clientId ?? "").slice(0, 6) })}</span>
              </span>
              <div class="ctl">
                <button class="btn ghost" disabled={!!apiBusy} onclick={apiLogout}>
                  <Icon name="logout" size={16} /> {t("src.api.logout")}
                </button>
                <button class="btn primary" disabled={!!apiBusy} onclick={apiLoad}>
                  {#if apiBusy === "load"}<span class="spinner"></span> {t("common.loading")}{:else}<Icon name="download" size={16} /> {t("src.api.load")}{/if}
                </button>
              </div>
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
    </div>
  {/if}
  </div>
  {/key}
</div>
</div>
{/if}

<style>
  .spacer {
    flex: 1;
  }

  /* --- big busy card while the library is read --- */
  .busy {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s5);
    margin: 0 var(--s3) var(--s3);
    padding: var(--s5) var(--s5);
    border: 1px solid var(--accent-line);
    border-radius: var(--r-lg);
    background: var(--accent-soft);
    overflow: hidden;
    animation: busy-glow 2.4s ease-in-out infinite;
  }
  @keyframes busy-glow {
    50% {
      box-shadow: 0 0 0 4px var(--focus-ring);
    }
  }
  .bvin {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    flex: none;
  }
  .bvin .spinner {
    transform-origin: center;
    scale: 3.4;
  }
  .btx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .btt {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .bsb {
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .bbar {
    position: relative;
    display: block;
    height: 4px;
    margin-top: 6px;
    border-radius: 99px;
    background: var(--line);
    overflow: hidden;
  }
  .bbar span {
    position: absolute;
    inset: 0 auto 0 0;
    width: 35%;
    border-radius: inherit;
    background: linear-gradient(90deg, #1db954, #4fb8e8, #9f8cff, #ff0033);
    animation: busy-slide 1.6s var(--ease-move) infinite;
  }
  @keyframes busy-slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(290%);
    }
  }
  .beq {
    flex: none;
    display: grid;
  }

  /* --- next step, under the tiles --- */
  .nextcard {
    display: flex;
    align-items: center;
    gap: var(--s4);
    margin-top: var(--s3);
    padding: var(--s4);
    border: 1px solid var(--accent-line);
    border-radius: var(--r-lg);
    background: var(--accent-soft);
  }
  .nic {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: var(--r);
    background: var(--surface);
    color: var(--accent);
  }
  .ntx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nt {
    font-weight: 600;
  }
  .nd {
    font-size: var(--fs-sm);
    color: var(--muted);
  }

  /* --- loaded library: header line + Argus summary tiles --- */
  .ready {
    margin-bottom: var(--s6);
  }
  .ready-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--s2);
    min-height: 32px;
    margin-bottom: var(--s2);
  }
  .ready-head h3 {
    font-size: var(--fs-md);
    font-weight: 600;
  }
  .src-name {
    font-size: var(--fs-sm);
    margin-left: var(--s1);
  }
  .okmark {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--ok-soft);
    color: var(--ok);
  }
  .chev {
    display: grid;
    color: var(--muted);
    transition: transform var(--t) var(--ease);
  }
  .chev.up {
    transform: rotate(180deg);
  }
  /* One bordered card, tiles divided by hairlines. The hairlines are drawn as
     outward shadows clipped by the card, so they stay right when tiles wrap. */
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(128px, 1fr));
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
    box-shadow:
      -1px 0 0 0 var(--line),
      0 -1px 0 0 var(--line);
    animation: rise var(--t-slow) var(--ease) both;
  }
  .tile:nth-child(2) {
    animation-delay: 30ms;
  }
  .tile:nth-child(3) {
    animation-delay: 60ms;
  }
  .tile:nth-child(4) {
    animation-delay: 90ms;
  }
  .tile:nth-child(5) {
    animation-delay: 120ms;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .tl1 {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: var(--fs-sm);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
  }
  .dot.dim {
    background: var(--line-3);
  }
  .big {
    margin-top: 2px;
    font-family: var(--font-display);
    font-size: var(--fs-2xl);
    line-height: 36px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .big.dim {
    color: var(--muted);
  }
  .tl3 {
    font-size: var(--fs-xs);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* --- group titles (Windows Settings) --- */
  .gtitle {
    font-size: var(--fs-md);
    font-weight: 600;
    margin: 0 0 var(--s2) 2px;
  }

  /* --- entrance: hero, then the cards, then the panel --- */
  .enter {
    animation: step-in 420ms var(--ease) backwards;
    animation-delay: var(--delay, 0ms);
  }
  @keyframes step-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .enter {
      animation-delay: 0ms;
    }
  }

  /* --- source choice: three picture cards --- */
  .modes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--s3);
    margin-bottom: var(--s5);
  }
  .modes:focus {
    outline: none;
  }
  .scard {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    min-width: 0;
    min-height: 150px;
    padding: 10px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface-glass);
    -webkit-backdrop-filter: var(--glass-blur);
    backdrop-filter: var(--glass-blur);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition:
      border-color var(--t) var(--ease-soft),
      box-shadow var(--t-slow) var(--ease),
      background-color var(--t-fast) var(--ease-soft),
      transform var(--t-slow) var(--ease);
  }
  .scard:hover {
    border-color: var(--line-3);
    transform: translateY(-2px);
  }
  .scard:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .scard:focus-visible {
    outline-offset: 2px;
  }
  .scard.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 5%, var(--surface-glass));
    box-shadow:
      0 0 0 1px var(--accent),
      0 10px 28px -12px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  /* The radio, as a badge in the corner: empty ring, then filled with a tick. */
  .tick {
    position: absolute;
    top: 16px;
    right: 16px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 1.5px solid var(--check);
    background: var(--surface);
    color: transparent;
    transition:
      background-color var(--t) var(--ease),
      border-color var(--t) var(--ease),
      color var(--t-fast) var(--ease),
      transform var(--t-slow) var(--ease);
  }
  .scard.on .tick {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
    transform: scale(1.08);
  }
  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 0 2px;
  }
  .thead {
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
  }
  .thead .tt {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .thead .pill {
    flex: none;
  }
  .meta .td {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }

  @media (max-width: 720px) {
    .modes {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--s2);
    }
    .scard {
      flex-direction: row;
      align-items: center;
      min-height: 0;
    }
    .scard > :global(.art) {
      width: 128px;
      flex: none;
    }
    .meta {
      flex: 1;
      padding-right: 28px;
    }
    .tick {
      top: 50%;
      right: 12px;
      margin-top: -10px;
    }
  }

  /* --- shared settings-row vocabulary --- */
  .ic {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
    transition:
      background-color var(--t) var(--ease),
      color var(--t) var(--ease);
  }
  .txt {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .tt {
    font-size: var(--fs-md);
    color: var(--text);
  }
  .td {
    font-size: var(--fs-xs);
    color: var(--muted);
    line-height: 1.45;
  }
  .td :global(strong) {
    color: var(--text-2);
    font-weight: 600;
  }

  .group {
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface-glass);
    backdrop-filter: var(--glass-blur);
    overflow: hidden;
  }
  .srow {
    display: flex;
    align-items: center;
    gap: var(--s4);
    min-height: 64px;
    padding: var(--s3) var(--s4);
  }
  .srow.tall {
    align-items: flex-start;
  }
  .srow > .txt {
    flex: 1;
  }
  .group > :global(* + *) {
    border-top: 1px solid var(--line);
  }
  .srow.status {
    min-height: 48px;
    padding-top: var(--s2);
    padding-bottom: var(--s2);
    background: var(--surface-2);
  }
  .srow.status .ic {
    background: transparent;
    color: var(--accent);
  }
  .srow.status .td {
    flex: 1;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex: none;
  }
  .avatar {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent);
  }

  /* expander (Fluent) */
  .exp {
    margin-top: var(--s3);
  }
  .exp-head {
    width: 100%;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .exp-head:hover {
    background: var(--hover);
  }
  .exp-head:focus-visible {
    outline-offset: -2px;
  }
  .exp-body {
    padding: var(--s4) var(--s4) var(--s4) calc(var(--s4) + 32px + var(--s4));
    overflow: hidden;
  }
  .srow.inset {
    min-height: 0;
    margin-top: var(--s3);
    padding: var(--s3);
    border-radius: var(--r);
    background: var(--surface-2);
  }

  /* --- the two notes as chips that open in place --- */
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
    margin-top: var(--s3);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 8px 0 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    font: inherit;
    font-size: var(--fs-xs);
    font-weight: 600;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition:
      border-color var(--t-fast) var(--ease-soft),
      background-color var(--t-fast) var(--ease-soft),
      transform var(--t) var(--ease);
  }
  .chip:active {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }
  .chip.neutral {
    background: var(--surface-2);
    color: var(--text-2);
  }
  .chip.neutral:hover,
  .chip.neutral.open {
    border-color: var(--line-3);
  }
  .chip.warn {
    background: var(--warn-soft);
    border-color: color-mix(in srgb, var(--warn) 30%, transparent);
    color: var(--warn);
  }
  .chip.warn:hover,
  .chip.warn.open {
    border-color: var(--warn);
  }
  .chip .chev {
    color: currentColor;
    opacity: 0.8;
  }
  .ibar.fold {
    margin-top: var(--s2);
  }

  /* The sign-in button breathes while it waits: a soft accent glow that
     swells and fades every 2.4 s (opacity only; off under reduced motion). */
  .breathe {
    position: relative;
  }
  .breathe::after {
    content: "";
    position: absolute;
    inset: -1px;
    border-radius: inherit;
    box-shadow:
      0 0 0 3px color-mix(in srgb, var(--accent) 22%, transparent),
      0 0 18px 2px color-mix(in srgb, var(--accent) 45%, transparent);
    opacity: 0;
    pointer-events: none;
    animation: breathe 2.4s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      opacity: 1;
    }
  }

  /* --- InfoBar (Fluent) --- */
  .ibar {
    display: flex;
    align-items: flex-start;
    gap: var(--s3);
    padding: 10px var(--s3);
    border-radius: var(--r);
    border: 1px solid var(--line);
    font-size: var(--fs-sm);
    line-height: 1.5;
    color: var(--text-2);
  }
  .ibar > :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  .ibar :global(strong) {
    color: var(--text);
    font-weight: 600;
  }
  .ib {
    min-width: 0;
  }
  .ibar.info {
    background: var(--info-soft);
    margin-bottom: var(--s3);
  }
  .ibar.info > :global(svg) {
    color: var(--info);
  }
  .ibar.warn {
    background: var(--warn-soft);
  }
  .ibar.warn > :global(svg) {
    color: var(--warn);
  }
  .ibar.neutral {
    background: var(--surface-2);
  }
  .ibar.neutral > :global(svg) {
    color: var(--muted);
  }
  .ibar .linklike {
    font-size: inherit;
  }
  .ibar.warn .linklike {
    color: var(--warn);
    text-decoration-color: currentColor;
  }

  /* --- guides --- */
  .guide {
    list-style: none;
    counter-reset: g;
    margin: var(--s3) 0 var(--s1);
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    font-size: var(--fs-sm);
  }
  .guide li {
    counter-increment: g;
    position: relative;
    padding-left: 28px;
    color: var(--text-2);
    line-height: 1.5;
  }
  .guide li::before {
    content: counter(g);
    position: absolute;
    left: 0;
    top: 1px;
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: 11px;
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
    margin: var(--s4) 0;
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

  /* --- links --- */
  .linkrow {
    display: flex;
    gap: var(--s2);
    margin-top: var(--s3);
  }
  .linkrow > .input {
    flex: 1;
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
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  .lk {
    display: flex;
    align-items: center;
    gap: var(--s4);
    min-height: 48px;
    padding: var(--s2) var(--s4);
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
    width: 32px;
    height: 24px;
    flex: none;
    color: var(--muted);
  }
  .lk.ok .lkic {
    color: var(--ok);
  }
  .lk.error .lkic {
    color: var(--bad);
  }
  .lkb {
    flex: 1;
    min-width: 0;
  }
  .lkt {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lks {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .lk.error .lks {
    color: var(--bad);
  }
  .trunc {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin-top: 2px;
    font-size: var(--fs-xs);
    color: var(--warn);
  }
  .trunc :global(svg) {
    margin-top: 2px;
    flex: none;
  }
  .trunc .linklike {
    color: var(--warn);
    font-size: inherit;
  }
  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2);
    margin-top: var(--s2);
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
    font-size: var(--fs-xs);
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
    padding: var(--s3) var(--s4) var(--s3) calc(var(--s4) + 32px + var(--s4));
    font-size: var(--fs-sm);
  }

  @media (max-width: 640px) {
    .srow:not(.status) {
      flex-wrap: wrap;
    }
  }
</style>
