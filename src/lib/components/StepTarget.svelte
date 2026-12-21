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

<h3 class="gtitle">{app.ytm ? t("tgt.connectedAs") : t("tgt.accountTitle")}</h3>
{#if app.ytm}
  <div class="group" transition:slide={{ duration: dur(240), easing: easeOut }}>
    <div class="srow">
      <div class="avatar">{(app.ytm.name ?? app.ytm.handle ?? "?").slice(0, 1).toLocaleUpperCase()}</div>
      <div class="txt">
        <span class="tt">{app.ytm.name ?? t("tgt.unnamed")}</span>
        <span class="td">{app.ytm.handle ?? "music.youtube.com"}</span>
      </div>
      <div class="ctl">
        <span class="pill ok">{t("tgt.connected")}</span>
        <button class="btn" onclick={disconnect} disabled={busy === "disconnect"}>
          {#if busy === "disconnect"}<span class="spinner"></span>{:else}<Icon name="logout" size={16} />{/if}
          {t("tgt.disconnect")}
        </button>
      </div>
    </div>
  </div>
{:else}
  <div class="group hero">
    <div class="srow">
      <span class="ic big"><Icon name="music" size={20} stroke={1.7} /></span>
      <div class="txt">
        <span class="tt strong">{t("tgt.heroTitle")}</span>
        <span class="td">{t("tgt.heroBody")}</span>
      </div>
      {#if !waiting}
        <div class="ctl">
          <button class="btn primary" onclick={login}>
            <Icon name="user" size={16} />
            {t("tgt.login")}
          </button>
        </div>
      {/if}
    </div>
    {#if waiting}
      <div class="srow status" role="status" transition:slide={{ duration: dur(167), easing: easeOut }}>
        <span class="ic"><span class="spinner"></span></span>
        <span class="td">{t("tgt.waiting")}</span>
        <div class="ctl"><button class="btn sm" onclick={cancelLogin}>{t("common.cancel")}</button></div>
      </div>
    {/if}
  </div>
{/if}

<div class="ibar">
  <Icon name="shield" size={16} />
  <p><strong>{t("tgt.securityTitle")}</strong> <Rich text={t("tgt.securityNote")} /></p>
</div>

{#if !app.ytm}
  <div class="group exp">
    <button class="srow exp-head" onclick={() => (advanced = !advanced)} aria-expanded={advanced} aria-controls="adv-body">
      <span class="ic"><Icon name="terminal" size={18} /></span>
      <span class="txt">
        <span class="tt">{t("tgt.adv.title")}</span>
        <span class="td">{t("tgt.adv.desc")}</span>
      </span>
      <span class={["chev", { open: advanced }]}><Icon name="chevronDown" size={16} /></span>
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
          <textarea
            id="hdrs"
            class={["textarea mono", { "hidden-text": !reveal }]}
            rows="8"
            bind:value={headers}
            placeholder={"accept: */*\ncookie: …\nx-goog-authuser: 0\n…"}
            spellcheck="false"
            autocomplete="off"
          ></textarea>
          <div class="ta-foot">
            <span class="faint small tnum">{t("tgt.adv.chars", { n: headers.length })}</span>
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
  .gtitle {
    font-size: var(--fs-md);
    font-weight: 600;
    margin: 0 0 var(--s2) 2px;
  }

  /* --- settings card rows (Windows Settings) --- */
  .group {
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface-glass);
    backdrop-filter: var(--glass-blur);
    overflow: hidden;
  }
  .group > :global(* + *) {
    border-top: 1px solid var(--line);
  }
  .srow {
    display: flex;
    align-items: center;
    gap: var(--s4);
    min-height: 64px;
    padding: var(--s3) var(--s4);
  }
  .hero .srow:first-child {
    min-height: 88px;
    padding-top: var(--s4);
    padding-bottom: var(--s4);
  }
  .txt {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .tt {
    font-size: var(--fs-md);
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tt.strong {
    font-weight: 600;
  }
  .td {
    font-size: var(--fs-xs);
    color: var(--muted);
    line-height: 1.45;
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex: none;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: var(--r);
    background: var(--bg-2);
    color: var(--muted);
  }
  .ic.big {
    width: 40px;
    height: 40px;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .avatar {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent);
    font-family: var(--font-display);
    font-size: var(--fs-md);
    font-weight: 600;
    animation: seal-in var(--t-slow) var(--ease) both;
  }
  @keyframes seal-in {
    from {
      transform: scale(0.8);
      opacity: 0;
    }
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

  /* --- InfoBar (Fluent, informational) --- */
  .ibar {
    display: flex;
    align-items: flex-start;
    gap: var(--s3);
    margin: var(--s3) 0;
    padding: 10px var(--s3);
    border-radius: var(--r);
    border: 1px solid var(--line);
    background: var(--info-soft);
    color: var(--text-2);
    font-size: var(--fs-sm);
    line-height: 1.5;
  }
  .ibar > :global(svg) {
    color: var(--info);
    flex: none;
    margin-top: 2px;
  }
  .ibar :global(strong) {
    color: var(--text);
    font-weight: 600;
  }

  /* --- Expander (Fluent) --- */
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
  .chev {
    display: grid;
    transition: transform var(--t) var(--ease);
    color: var(--muted);
  }
  .chev.open {
    transform: rotate(180deg);
  }
  .adv-body {
    padding: var(--s4) var(--s4) var(--s4) calc(var(--s4) + 32px + var(--s4));
    overflow: hidden;
  }
  .guide {
    list-style: none;
    counter-reset: g;
    margin: 0 0 var(--s4);
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
  .guide li {
    counter-increment: g;
    position: relative;
    padding-left: 28px;
    color: var(--text-2);
    font-size: var(--fs-sm);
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
    font-size: var(--fs-xs);
  }

  @media (max-width: 640px) {
    .srow:not(.status) {
      flex-wrap: wrap;
    }
    .adv-body {
      padding-left: var(--s4);
    }
  }
</style>
