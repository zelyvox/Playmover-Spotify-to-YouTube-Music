// Light or dark theme. Dark by default (operator, 2026-12-21); the user can
// pick light or "follow the system" in settings. static/theme-init.js applies the same
// rule before the first paint.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "./api";

export type ThemePref = "system" | "light" | "dark";

const STORE = "nakil.theme";

function readPref(): ThemePref {
  try {
    const v = localStorage.getItem(STORE);
    if (v === "light" || v === "dark" || v === "system") return v;
  } catch {
    /* storage may be unavailable */
  }
  return "dark";
}

class Theme {
  pref = $state<ThemePref>("dark");
  systemDark = $state(false);

  constructor() {
    if (typeof window === "undefined") return;
    this.pref = readPref();
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    this.systemDark = mq.matches;
    mq.addEventListener?.("change", (e) => {
      this.systemDark = e.matches;
      this.apply();
    });
    this.apply();
  }

  get dark(): boolean {
    return this.pref === "dark" || (this.pref === "system" && this.systemDark);
  }

  set(p: ThemePref) {
    this.pref = p;
    try {
      localStorage.setItem(STORE, p);
    } catch {
      /* ignore */
    }
    this.apply();
  }

  apply() {
    const mode = this.dark ? "dark" : "light";
    document.documentElement.dataset.theme = mode;
    // Windows paints the title bar from its own setting; keep it in step
    // with the page so a light app never sits under a dark title bar.
    if (isTauri) getCurrentWindow().setTheme(mode).catch(() => {});
  }
}

export const theme = new Theme();
