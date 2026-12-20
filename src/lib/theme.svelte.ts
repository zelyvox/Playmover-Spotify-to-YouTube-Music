// Light ("Kâğıt") or dark ("Erik") theme. Default follows the system;
// the user can pin one in settings. static/theme-init.js applies the same
// rule before the first paint.

export type ThemePref = "system" | "light" | "dark";

const STORE = "nakil.theme";

function readPref(): ThemePref {
  try {
    const v = localStorage.getItem(STORE);
    if (v === "light" || v === "dark" || v === "system") return v;
  } catch {
    /* storage may be unavailable */
  }
  return "system";
}

class Theme {
  pref = $state<ThemePref>("system");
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
    document.documentElement.dataset.theme = this.dark ? "dark" : "light";
  }
}

export const theme = new Theme();
