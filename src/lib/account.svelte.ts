// The YouTube Music account: signing in, out and switching. One instance,
// shared by the target step and the status bar, so both show the same state.

import * as api from "./api";
import { app, errMessage } from "./state.svelte";
import { t } from "./i18n/index.svelte";

class Account {
  busy = $state<"" | "login" | "connect" | "logout">("");
  /** Signed in or out in this run: the start-up check must not overwrite it. */
  touched = false;
  /** An older sign-in that ends late must not end a newer one. */
  #seq = 0;

  /** The account must stay while a job uses it. */
  readonly locked = $derived(app.matching || app.transferring || app.preparing);

  get label(): string {
    return app.ytm ? (app.ytm.name ?? app.ytm.handle ?? t("side.connected")) : t("side.notConnected");
  }

  async login() {
    if (this.busy) return;
    const mine = ++this.#seq;
    this.touched = true;
    this.busy = "login";
    try {
      const a = await api.ytmLoginWindow();
      if (mine !== this.#seq) return;
      this.#connected(a);
    } catch (e) {
      if (mine === this.#seq && api.toAppError(e).kind !== "cancelled") app.error(e, t("tgt.loginError"));
    } finally {
      if (mine === this.#seq) this.busy = "";
    }
  }

  async cancelLogin() {
    try {
      await api.ytmLoginCancel();
    } catch (e) {
      app.error(e);
    }
  }

  /** Fallback: pasted request headers. True when it worked. */
  async connect(headers: string): Promise<boolean> {
    if (this.busy) return false;
    this.touched = true;
    this.busy = "connect";
    try {
      this.#connected(await api.ytmConnect(headers));
      return true;
    } catch (e) {
      app.toast("error", t("tgt.headersError"), errMessage(e), 9000);
      return false;
    } finally {
      this.busy = "";
    }
  }

  /** True when signed out. */
  async logout(): Promise<boolean> {
    if (this.busy || this.locked) return false;
    this.touched = true;
    this.busy = "logout";
    try {
      await api.ytmDisconnect();
      app.ytm = null;
      app.accountChanged();
      return true;
    } catch (e) {
      app.error(e, t("tgt.disconnectError"));
      return false;
    } finally {
      this.busy = "";
    }
  }

  /** The sign-in window keeps its session, so the old account goes first. */
  async switchAccount() {
    if (await this.logout()) await this.login();
  }

  #connected(a: NonNullable<typeof app.ytm>) {
    app.ytm = a;
    app.accountChanged();
    app.toast("success", t("tgt.connectedToast"), a.name ?? a.handle ?? "");
  }
}

export const account = new Account();
