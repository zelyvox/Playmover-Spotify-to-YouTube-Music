// Tiny i18n: a rune-backed locale, typed keys, `{param}` interpolation and
// `one|other` plural forms driven by the `n` param.

import { tr } from "./tr";
import { en } from "./en";

export type Locale = "tr" | "en";
export type Key = keyof typeof tr;
export type Dict = Record<Key, string>;

const DICTS: Record<Locale, Dict> = { tr, en };
const STORE = "nakil.locale";

export const LOCALES: { id: Locale; label: string }[] = [
  { id: "tr", label: "Türkçe" },
  { id: "en", label: "English" },
];

function initial(): Locale {
  if (typeof window === "undefined") return "tr";
  try {
    const saved = localStorage.getItem(STORE);
    if (saved === "tr" || saved === "en") return saved;
  } catch {
    /* storage may be unavailable */
  }
  return (navigator.language || "").toLowerCase().startsWith("tr") ? "tr" : "en";
}

class I18n {
  locale = $state<Locale>(initial());

  constructor() {
    if (typeof document !== "undefined") document.documentElement.lang = this.locale;
  }

  set(l: Locale) {
    this.locale = l;
    try {
      localStorage.setItem(STORE, l);
    } catch {
      /* ignore */
    }
    if (typeof document !== "undefined") document.documentElement.lang = l;
  }

  get tag() {
    return this.locale === "tr" ? "tr-TR" : "en-US";
  }
}

export const i18n = new I18n();

/** Locale-aware number. */
export function num(n: number, digits = 0): string {
  return n.toLocaleString(i18n.tag, { maximumFractionDigits: digits, minimumFractionDigits: digits });
}

export function t(key: Key, params?: Record<string, string | number>): string {
  let s = DICTS[i18n.locale][key] ?? tr[key] ?? key;
  if (params) {
    const n = params.n;
    if (s.includes("|") && typeof n === "number") {
      const [one, other] = s.split("|");
      s = n === 1 ? one : other;
    }
    s = s.replace(/\{(\w+)\}/g, (_, k: string) => {
      const v = params[k];
      if (v === undefined) return `{${k}}`;
      return typeof v === "number" ? num(v) : v;
    });
  }
  return s;
}
