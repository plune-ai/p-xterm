// Saved sessions from sessions.json (pxterm-store), their edits and imports (MobaXterm, mRemoteNG, CSV, PuTTY).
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

  /** Hosts of ~/.ssh/config waiting for the user to pick (WBS 4.2.3.4); null = dialog closed. */
  suggestions = $state<{ session: Session; exists: boolean }[] | null>(null);

  async importSessions() {
    const path = window.prompt(m.import_path(), "")?.trim();
    if (!path) return;
    if (path.toLowerCase() === "ssh") {
      try {
        const found = await ipc.sshConfigSuggestions();
        if (found.length) this.suggestions = found;
        else setStatus(m.ssh_config_none());
      } catch (err) {
        setStatus(m.import_failed({ error: String(err) }));
      }
      return;
    }
    const putty = path.toLowerCase() === "putty";
    // Only MobaXterm files carry passwords PXterm can decrypt.
    const mobaxterm = !putty && !/\.(xml|csv)$/i.test(path);
    const master = mobaxterm ? window.prompt(m.import_master(), "") : null;
    const savePasswords = mobaxterm && window.confirm(m.import_save_passwords());
    try {
      const r = putty ? await ipc.sessionsImportPutty() : await ipc.sessionsImport(path, master || null, savePasswords);
      await this.load();
      let msg: string = m.import_done({ added: r.added, skipped: r.skipped });
      if (savePasswords) msg += m.import_passwords_saved({ count: r.passwords_saved });
      if (r.passwords_not_decrypted) msg += m.import_passwords_undecrypted({ count: r.passwords_not_decrypted });
      setStatus(msg);
    } catch (err) {
      setStatus(m.import_failed({ error: String(err) }));
    }
  }

  async addPicked(picked: Session[]) {
    this.suggestions = null;
    if (!picked.length) return;
    try {
      const r = await ipc.sessionsAdd(picked);
      await this.load();
      setStatus(m.import_done({ added: r.added, skipped: r.skipped }));
    } catch (err) {
      setStatus(m.import_failed({ error: String(err) }));
    }
  }
}

export const sessions = new Sessions();
