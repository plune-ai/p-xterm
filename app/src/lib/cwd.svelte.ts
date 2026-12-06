// Tracks the current directory of each terminal tab, so the SFTP panel can
// follow it (WBS 4.3.3). Non-invasive: we never probe the remote shell — we
// only watch what the user types and resolve `cd` commands ourselves (the
// parsing lives in cdparse.ts). The home directory comes once from the SFTP
// channel (canonicalize of ".").
//
// Like every prompt-tracking approach (MobaXterm shows the same limits with
// its TenterDeTrouverLeCWD), this cannot see directory changes made by
// programs, subshells or ssh-hops inside the session; the tracked value is a
// best-effort hint, and the user can always type a path by hand.
import { CdTracker, type DirInfo } from "./cdparse";

class Cwd {
  /** Per tab id; `cwd` is null until home is known or the first absolute cd. */
  byTab = $state<Record<string, DirInfo>>({});
  private tracker = new CdTracker();

  setHome(tabId: string, home: string) {
    this.tracker.setHome(tabId, home);
    this.sync(tabId);
  }

  forget(tabId: string) {
    this.tracker.forget(tabId);
    const next = { ...this.byTab };
    delete next[tabId];
    this.byTab = next;
  }

  /** Feed raw terminal input of a tab (what the user types). */
  noteInput(tabId: string, data: string) {
    if (this.tracker.noteInput(tabId, data)) this.sync(tabId);
  }

  private sync(tabId: string) {
    const info = this.tracker.of(tabId);
    if (info) this.byTab = { ...this.byTab, [tabId]: { ...info } };
  }
}

export const cwd = new Cwd();
