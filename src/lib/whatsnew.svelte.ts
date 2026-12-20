// "What's new" dialog state. Opens once on the first start of a new version;
// the last version the user saw is kept in localStorage. The sidebar version
// label reopens it at any time.

import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "./api";
import { CHANGELOG, LATEST, cmpVersion, type Release } from "./changelog";

const STORE = "nakil.lastSeenVersion";
const PREV = "nakil.previousVersion";

function read(key: string): string {
  try {
    return localStorage.getItem(key) ?? "";
  } catch {
    return "";
  }
}
function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* storage may be unavailable */
  }
}

class WhatsNew {
  /** Running app version ("0.1.0"). */
  version = $state(LATEST.version);
  /** Version the user ran before this one; "" on a first install. */
  previous = $state("");
  open = $state(false);

  async init() {
    if (isTauri) {
      try {
        this.version = await getVersion();
      } catch {
        /* keep the bundled version */
      }
    }
    const seen = read(STORE);
    if (seen && cmpVersion(seen, this.version) >= 0) {
      // Already seen: keep showing the version it was updated from.
      this.previous = read(PREV);
      return;
    }
    this.previous = seen;
    write(PREV, seen);
    // Only open when there are notes for this version.
    if (this.release) this.open = true;
  }

  /** Notes for the running version, or the newest bundled ones. */
  get release(): Release | undefined {
    return CHANGELOG.find((r) => r.version === this.version);
  }

  show() {
    this.open = true;
  }

  close() {
    this.open = false;
    write(STORE, this.version);
  }
}

export const whatsNew = new WhatsNew();
