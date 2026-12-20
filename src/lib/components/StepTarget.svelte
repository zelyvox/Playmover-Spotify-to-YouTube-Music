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
    <div class="glow" aria-hidden="true"></div>
    <div class="hero-ic"><Icon name="music" size={28} stroke={1.6} /></div>
    <h2>{t("tgt.heroTitle")}</h2>
    <p class="muted">{t("tgt.heroBody")}</p>
    {#if waiting}
      <div class="waiting" role="status">
        <span class="spinner"></span>
        <span>{t("tgt.waiting")}</span>
        <button class="btn sm" onclick={cancelLogin}>{t("common.cancel")}</button>
      </div>
    {:else}
      <button class="btn primary lg" onclick={login}>
        <Icon name="user" size={17} />
        {t("tgt.login")}
      </button>
    {/if}
  </div>
{/if}

<div class="note">
  <Icon name="shield" size={18} />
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
    gap: 16px;
    padding: 20px 22px;
    background:
      linear-gradient(120deg, rgba(159, 140, 255, 0.1), rgba(242, 97, 122, 0.06) 60%, transparent),
      var(--surface);
  }
  .avatar {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    background: var(--grad);
    color: #0b0d12;
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 700;
  }
  .lbl {
    font-size: 12px;
    color: var(--muted);
  }
  .nm {
    font-family: var(--font-display);
    font-size: 19px;
    font-weight: 650;
  }
  .hd {
    font-size: 13px;
  }

  .hero {
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 40px 28px 34px;
  }
  .glow {
    position: absolute;
    inset: -40% -10% auto;
    height: 260px;
    background: radial-gradient(closest-side, rgba(159, 140, 255, 0.18), transparent),
      radial-gradient(closest-side at 70% 60%, rgba(242, 97, 122, 0.12), transparent);
    pointer-events: none;
  }
  .hero > :not(.glow) {
    position: relative;
  }
  .hero-ic {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 20px;
    background: var(--grad);
    color: #0b0d12;
    box-shadow: 0 16px 40px -16px rgba(242, 97, 122, 0.6);
    margin-bottom: 6px;
  }
  .hero h2 {
    font-size: 21px;
  }
  .hero p {
    max-width: 520px;
    margin-bottom: 10px;
  }
  .waiting {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px 10px 16px;
    border-radius: 12px;
    border: 1px solid var(--line-2);
    background: rgba(255, 255, 255, 0.03);
    color: var(--text-2);
  }

  .note {
    display: flex;
    gap: 12px;
    margin: 16px 0;
    padding: 12px 16px;
    border-radius: 12px;
    background: rgba(79, 184, 232, 0.06);
    border: 1px solid rgba(79, 184, 232, 0.18);
    color: var(--text-2);
    font-size: 13px;
  }
  .note :global(svg) {
    color: var(--a2);
    flex: none;
    margin-top: 1px;
  }
  .note :global(strong) {
    color: var(--text);
  }

  .adv {
    overflow: hidden;
  }
  .adv-head {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 20px;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .adv-head:hover {
    background: rgba(255, 255, 255, 0.02);
  }
  .at {
    font-weight: 600;
  }
  .ad {
    font-size: 13px;
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chev {
    transition: transform 0.2s var(--ease);
    color: var(--muted);
  }
  .chev.open {
    transform: rotate(180deg);
  }
  .adv-body {
    padding: 4px 22px 22px;
    border-top: 1px solid var(--line);
  }
  .guide {
    list-style: none;
    counter-reset: g;
    margin: 18px 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px 24px;
  }
  .guide li {
    counter-increment: g;
    position: relative;
    padding-left: 36px;
    color: var(--text-2);
    font-size: 13.5px;
  }
  .guide li::before {
    content: counter(g);
    position: absolute;
    left: 0;
    top: 0;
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
    gap: 10px;
    margin-top: 12px;
  }
  .small {
    font-size: 12.5px;
  }

  @media (max-width: 1060px) {
    .guide {
      grid-template-columns: 1fr;
    }
  }

  .adv-head {
    -webkit-tap-highlight-color: transparent;
    transition:
      background-color var(--t-fast) var(--ease),
      border-color var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      box-shadow var(--t) var(--ease),
      transform var(--t) var(--ease-spring);
  }
  .adv-head:active:not(:disabled) {
    transform: scale(var(--press));
    transition-duration: 60ms;
  }

  .account .avatar {
    animation: seal-in 0.45s var(--ease-spring) both;
  }
  @keyframes seal-in {
    from {
      transform: scale(0.6);
      opacity: 0;
    }
  }
</style>
