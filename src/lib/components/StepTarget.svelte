<script lang="ts">
  import { slide } from "svelte/transition";
  import { dur, easeOut } from "$lib/motion.svelte";
  import { app, errMessage } from "$lib/state.svelte";
  import * as api from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import Rich from "./Rich.svelte";

  let waiting = $state(false);
  let busy = $state<"" | "connect" | "disconnect">("");
  let advanced = $state(false);
  let headers = $state("");
  let reveal = $state(false);

  async function login() {
    waiting = true;
    try {
      app.ytm = await api.ytmLoginWindow();
      app.toast("success", t("tgt.connectedToast"), app.ytm.name ?? app.ytm.handle ?? "");
    } catch (e) {
      const kind = e && typeof e === "object" && "kind" in e ? String(e.kind) : "";
      if (kind !== "cancelled") app.error(e, t("tgt.loginError"));
    } finally {
      waiting = false;
    }
  }

  async function cancelLogin() {
    try {
      await api.ytmLoginCancel();
    } catch (e) {
      app.error(e);
    }
    waiting = false;
  }

  async function connectHeaders(e: Event) {
    e.preventDefault();
    busy = "connect";
    try {
      app.ytm = await api.ytmConnect(headers);
      headers = "";
      reveal = false;
      app.toast("success", t("tgt.connectedToast"), app.ytm.name ?? app.ytm.handle ?? "");
    } catch (err) {
      app.toast("error", t("tgt.headersError"), errMessage(err), 9000);
    } finally {
      busy = "";
    }
  }

  async function disconnect() {
    busy = "disconnect";
    try {
      await api.ytmDisconnect();
      app.ytm = null;
    } catch (e) {
      app.error(e, t("tgt.disconnectError"));
    } finally {
      busy = "";
    }
  }

</script>

{#if app.ytm}
  <div class="account card" transition:slide={{ duration: dur(240), easing: easeOut }}>
    <div class="avatar">{(app.ytm.name ?? app.ytm.handle ?? "?").slice(0, 1).toLocaleUpperCase()}</div>
    <div class="who">
      <div class="lbl">{t("tgt.connectedAs")}</div>
      <div class="nm">{app.ytm.name ?? t("tgt.unnamed")}</div>
      {#if app.ytm.handle}<div class="muted hd">{app.ytm.handle}</div>{/if}
    </div>
    <div class="spacer"></div>
    <span class="pill ok">{t("tgt.connected")}</span>
    <button class="btn ghost" onclick={disconnect} disabled={busy === "disconnect"}>
      <Icon name="logout" size={16} />
      {t("tgt.disconnect")}
    </button>
  </div>
{:else}
  <div class="hero card">
    <div class="hero-ic"><Icon name="music" size={22} stroke={1.7} /></div>
    <h2>{t("tgt.heroTitle")}</h2>
    <p class="muted">{t("tgt.heroBody")}</p>
    {#if waiting}
      <div class="waiting" role="status">
        <span class="spinner"></span>
        <span>{t("tgt.waiting")}</span>
        <button class="btn sm" onclick={cancelLogin}>{t("common.cancel")}</button>
      </div>
    {:else}
      <button class="btn primary" onclick={login}>
        <Icon name="user" size={17} />
        {t("tgt.login")}
      </button>
    {/if}
  </div>
{/if}

<div class="note">
  <Icon name="shield" size={16} />
  <p><Rich text={t("tgt.securityNote")} /></p>
</div>

{#if !app.ytm}
  <div class="adv card">
    <button class="adv-head" onclick={() => (advanced = !advanced)} aria-expanded={advanced} aria-controls="adv-body">
      <Icon name="terminal" size={18} />
      <span class="at">{t("tgt.adv.title")}</span>
      <span class="muted ad">{t("tgt.adv.desc")}</span>
      <span class="chev" class:open={advanced}><Icon name="chevronDown" size={16} /></span>
    </button>
    {#if advanced}
      <div id="adv-body" class="adv-body" transition:slide={{ duration: dur(240), easing: easeOut }}>
        <ol class="guide">
          <li><Rich text={t("tgt.adv.s1")} /></li>
          <li><Rich text={t("tgt.adv.s2")} /></li>
          <li><Rich text={t("tgt.adv.s3")} /></li>
          <li><Rich text={t("tgt.adv.s4")} /></li>
        </ol>
        <form onsubmit={connectHeaders}>
          <div class="ta-head">
            <label class="label" for="hdrs">{t("tgt.adv.label")}</label>
            <button type="button" class="btn sm ghost" onclick={() => (reveal = !reveal)} aria-pressed={reveal}>
              <Icon name={reveal ? "eyeOff" : "eye"} size={15} />
              {reveal ? t("tgt.adv.hide") : t("tgt.adv.show")}
            </button>
          </div>
          <div class="ta-wrap">
            <textarea
              id="hdrs"
              class="textarea mono"
              class:hidden-text={!reveal}
              rows="9"
              bind:value={headers}
              placeholder={"accept: */*\ncookie: …\nx-goog-authuser: 0\n…"}
              spellcheck="false"
              autocomplete="off"
            ></textarea>
          </div>
          <div class="ta-foot">
            <span class="faint small">{t("tgt.adv.chars", { n: headers.length })}</span>
            <div class="spacer"></div>
            <button class="btn" type="button" onclick={() => (headers = "")} disabled={!headers || !!busy}>{t("common.clear")}</button>
            <button class="btn primary" type="submit" disabled={!headers.trim() || !!busy}>
              {#if busy === "connect"}<span class="spinner"></span> {t("tgt.adv.connecting")}{:else}<Icon name="link" size={16} /> {t("tgt.adv.connect")}{/if}
            </button>
          </div>
        </form>
      </div>
    {/if}
  </div>
{/if}

<style>
  .spacer {
    flex: 1;
  }
  .account {
    display: flex;
    align-items: center;
    gap: var(--s4);
    padding: var(--s4) var(--s5);
  }
  .avatar {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent);
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: 600;
    animation: seal-in var(--t-slow) var(--ease) both;
  }
  @keyframes seal-in {
    from {
      transform: scale(0.8);
      opacity: 0;
    }
  }
  .lbl {
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .nm {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .hd {
    font-size: var(--fs-sm);
  }

  .hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: var(--s2);
    padding: var(--s10) var(--s8);
  }
  .hero-ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r-lg);
    background: var(--bg-2);
    color: var(--muted);
    margin-bottom: var(--s2);
  }
  .hero h2 {
    font-size: var(--fs-lg);
  }
  .hero p {
    max-width: 480px;
    margin-bottom: var(--s3);
  }
  .waiting {
    display: flex;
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
    margin: var(--s4) 0 var(--s6);
    padding: 0 var(--s1);
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .note :global(svg) {
    color: var(--faint);
    flex: none;
    margin-top: 2px;
  }
  .note :global(strong) {
    color: var(--text-2);
  }

  .adv {
    overflow: hidden;
  }
  .adv-head {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s3) var(--s4);
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition: background-color var(--t-fast) var(--ease-soft);
  }
  .adv-head:hover {
    background: var(--surface-2);
  }
  .adv-head > :global(svg) {
    color: var(--muted);
  }
  .at {
    font-weight: 600;
  }
  .ad {
    font-size: var(--fs-sm);
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chev {
    transition: transform var(--t) var(--ease);
    color: var(--muted);
  }
  .chev.open {
    transform: rotate(180deg);
  }
  .adv-body {
    padding: var(--s1) var(--s5) var(--s5);
    border-top: 1px solid var(--line);
  }
  .guide {
    list-style: none;
    counter-reset: g;
    margin: var(--s4) 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s3) var(--s6);
  }
  .guide li {
    counter-increment: g;
    position: relative;
    padding-left: var(--s8);
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .guide li::before {
    content: counter(g);
    position: absolute;
    left: 0;
    top: 0;
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--text-2);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .guide :global(strong) {
    color: var(--text);
  }
  .ta-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .ta-wrap {
    position: relative;
  }
  .hidden-text {
    -webkit-text-security: disc;
  }
  .ta-foot {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-top: var(--s3);
  }
  .small {
    font-size: var(--fs-sm);
  }

  @media (max-width: 1060px) {
    .guide {
      grid-template-columns: 1fr;
    }
  }
</style>
