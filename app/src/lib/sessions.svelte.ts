// Saved sessions from sessions.json (pxterm-store), their edits and the MobaXterm import.
import { ipc, type Session } from "./ipc";
import { setStatus } from "./status.svelte";
import { m } from "../paraglide/messages.js";

const UNDO_MS = 10_000;

class Sessions {
  list = $state<Session[]>([]);
  /** The last deleted session while it can still be brought back. */
  undo = $state<Session | null>(null);
  private undoTimer: ReturnType<typeof setTimeout> | undefined;

  async load() {
    try {
      this.list = await ipc.sessionsList();
    } catch (err) {
      this.list = [];
      setStatus(String(err));
    }
  }

  private async run<T>(action: () => Promise<T>): Promise<T | undefined> {
    try {
      const result = await action();
      await this.load();
      return result;
    } catch (err) {
      setStatus(String(err));
      return undefined;
    }
  }

  edit(id: string, patch: { name?: string; folder?: string; pinned?: boolean }) {
    return this.run(() => ipc.sessionEdit(id, patch));
  }

  duplicate(id: string) {
    return this.run(() => ipc.sessionDuplicate(id));
  }

  async remove(id: string) {
    const removed = await this.run(() => ipc.sessionDelete(id));
    if (!removed) return;
    this.undo = removed;
    clearTimeout(this.undoTimer);
    this.undoTimer = setTimeout(() => (this.undo = null), UNDO_MS);
  }

  async restore() {
    const s = this.undo;
    if (!s) return;
    this.undo = null;
    clearTimeout(this.undoTimer);
    await this.run(() => ipc.sessionRestore(s));
  }

  async importMobaxterm() {
    const path = window.prompt(m.import_path(), "");
    if (!path) return;
    const master = window.prompt(m.import_master(), "");
    const savePasswords = window.confirm(m.import_save_passwords());
    try {
      const r = await ipc.sessionsImport(path, master || null, savePasswords);
      await this.load();
      let msg: string = m.import_done({ added: r.added, skipped: r.skipped });
      if (savePasswords) msg += m.import_passwords_saved({ count: r.passwords_saved });
      if (r.passwords_not_decrypted) msg += m.import_passwords_undecrypted({ count: r.passwords_not_decrypted });
      setStatus(msg);
    } catch (err) {
      setStatus(m.import_failed({ error: String(err) }));
    }
  }
}

export const sessions = new Sessions();
