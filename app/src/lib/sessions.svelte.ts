// Saved sessions from sessions.json (pxterm-store) and the MobaXterm import.
import { ipc, type Session } from "./ipc";
import { setStatus } from "./status.svelte";
import { m } from "../paraglide/messages.js";

class Sessions {
  list = $state<Session[]>([]);

  async load() {
    try {
      this.list = await ipc.sessionsList();
    } catch (err) {
      this.list = [];
      setStatus(String(err));
    }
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
