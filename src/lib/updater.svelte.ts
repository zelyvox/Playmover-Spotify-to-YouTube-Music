// In-app updates (DECISIONS.md #8): check GitHub Releases quietly at start,
// then ASK. Nothing is downloaded or installed until the user says so.
// Outside Tauri (browser UI work) this stays idle.

import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "./api";

export type UpdateStatus = "idle" | "checking" | "uptodate" | "available" | "downloading" | "error";
/** Where an install is: shown as steps on the update screen. */
export type UpdateStage = "download" | "install" | "restart";

// Browser preview only (npm run dev, not Tauri): `?demo=update` plays a fake
// update so the screens can be designed; `?demo=update-error` fails midway.
const DEMO =
  !isTauri && import.meta.env.DEV && typeof location !== "undefined"
    ? new URLSearchParams(location.search).get("demo")
    : null;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

class Updater {
  status = $state<UpdateStatus>("idle");
  current = $state("");
  version = $state("");
  notes = $state("");
  /** 0..1 while downloading; -1 when the size is unknown. */
  progress = $state(0);
  /** The user chose "later" for this version in this run. */
  dismissed = $state(false);
  /** The update dialog is open (review, download, install, failure). */
  screen = $state(false);
  /** Release date of the offered version, YYYY-MM-DD, when the server says. */
  date = $state("");
  stage = $state<UpdateStage>("download");
  /** Downloaded and total bytes; total 0 when the server does not say. */
  got = $state(0);
  total = $state(0);
  #update: Update | null = null;

  async init() {
    if (DEMO === "update" || DEMO === "update-error") {
      this.current = "0.1.0";
      this.version = "0.2.0";
      this.notes =
        "- Eşleştirme daha hızlı\n- Eksikler raporunda arama bağlantıları düzeldi\n- Koyu temada okunabilirlik arttı";
      this.date = "2026-12-27";
      setTimeout(() => (this.status = "available"), 800);
      return;
    }
    if (!isTauri) return;
    try {
      this.current = await getVersion();
    } catch {
      /* version is cosmetic */
    }
    // Let the first screen settle; a failed quiet check stays silent.
    setTimeout(() => void this.check(false), 3000);
  }

  /** `manual` = the user asked; only then is "up to date"/"error" shown. */
  async check(manual: boolean) {
    if (!isTauri || this.status === "checking" || this.status === "downloading") return;
    this.status = "checking";
    try {
      const u = await check();
      await this.#drop();
      if (u) {
        this.#update = u;
        this.version = u.version;
        this.notes = u.body ?? "";
        this.date = (u.date ?? "").slice(0, 10);
        this.dismissed = false;
        this.status = "available";
      } else {
        this.status = manual ? "uptodate" : "idle";
      }
    } catch {
      this.status = manual ? "error" : "idle";
    }
  }

  later() {
    this.dismissed = true;
  }

  /** Open the dialog to review the offered update. */
  openScreen() {
    if (this.version) this.screen = true;
  }
  /** Close the dialog; not while the installer is about to take over. */
  closeScreen() {
    if (this.status === "downloading") return;
    this.screen = false;
  }
  get installing() {
    return this.status === "downloading";
  }

  async install() {
    if (this.status === "downloading") return;
    if (DEMO) return this.#demoInstall();
    const u = this.#update;
    if (!u) return;
    this.#begin();
    try {
      await u.download((e) => {
        if (e.event === "Started") {
          this.total = e.data.contentLength ?? 0;
          this.progress = this.total ? 0 : -1;
        } else if (e.event === "Progress") {
          this.got += e.data.chunkLength;
          if (this.total) this.progress = Math.min(1, this.got / this.total);
        } else if (e.event === "Finished") {
          this.progress = 1;
        }
      });
      this.stage = "install";
      // On Windows the installer closes the app itself here.
      await u.install();
      this.stage = "restart";
      await relaunch();
    } catch {
      this.status = "error";
    }
  }

  #begin() {
    this.status = "downloading";
    this.screen = true;
    this.stage = "download";
    this.progress = 0;
    this.got = 0;
    this.total = 0;
  }

  async #demoInstall() {
    this.#begin();
    this.total = 38_400_000;
    const fail = DEMO === "update-error";
    for (let i = 1; i <= 40; i++) {
      await sleep(90);
      this.got = Math.round((this.total * i) / 40);
      this.progress = i / 40;
      if (fail && i === 22) {
        this.status = "error";
        return;
      }
    }
    this.stage = "install";
    await sleep(1800);
    this.stage = "restart";
    await sleep(1500);
    // A real update relaunches here; the preview just returns.
    this.screen = false;
    this.status = "idle";
    this.version = "";
  }

  async #drop() {
    const old = this.#update;
    this.#update = null;
    try {
      await old?.close();
    } catch {
      /* resource already gone */
    }
  }
}

export const updater = new Updater();
