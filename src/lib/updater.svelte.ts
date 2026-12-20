// In-app updates (DECISIONS.md #8): check GitHub Releases quietly at start,
// then ASK. Nothing is downloaded or installed until the user says so.
// Outside Tauri (browser UI work) this stays idle.

import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "./api";

export type UpdateStatus = "idle" | "checking" | "uptodate" | "available" | "downloading" | "error";

class Updater {
  status = $state<UpdateStatus>("idle");
  current = $state("");
  version = $state("");
  notes = $state("");
  /** 0..1 while downloading; -1 when the size is unknown. */
  progress = $state(0);
  /** The user chose "later" for this version in this run. */
  dismissed = $state(false);
  #update: Update | null = null;

  async init() {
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

  async install() {
    const u = this.#update;
    if (!u || this.status === "downloading") return;
    this.status = "downloading";
    this.progress = 0;
    let total = 0;
    let got = 0;
    try {
      await u.downloadAndInstall((e) => {
        if (e.event === "Started") {
          total = e.data.contentLength ?? 0;
          this.progress = total ? 0 : -1;
        } else if (e.event === "Progress") {
          got += e.data.chunkLength;
          if (total) this.progress = Math.min(1, got / total);
        } else if (e.event === "Finished") {
          this.progress = 1;
        }
      });
      // On Windows the installer usually closes the app itself; this covers
      // the other platforms and the case where it did not.
      await relaunch();
    } catch {
      this.status = "error";
    }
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
