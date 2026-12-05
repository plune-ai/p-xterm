// Master password (WBS 4.2.2.2): on/off, locked/unlocked, and the dialog that asks for it.
import { ipc } from "./ipc";
import { setStatus } from "./status.svelte";
import { m } from "../paraglide/messages.js";

export type MasterMode = "enable" | "unlock" | "disable";

class Master {
  enabled = $state(false);
  unlocked = $state(false);
  /** The open dialog; `done` settles the promise of whoever opened it. */
  dialog = $state<{ mode: MasterMode; done: (ok: boolean) => void } | null>(null);

  async load() {
    const s = await ipc.masterStatus();
    this.enabled = s.enabled;
    this.unlocked = s.unlocked;
  }

  /** Opens the dialog; true once the action went through. A second request reuses the open one. */
  ask(mode: MasterMode): Promise<boolean> {
    if (this.dialog) return Promise.resolve(false);
    return new Promise((resolve) => {
      this.dialog = {
        mode,
        done: (ok) => {
          this.dialog = null;
          resolve(ok);
        },
      };
    });
  }

  /** Runs the dialog's action; throws the backend's message for the dialog to show. */
  async submit(mode: MasterMode, password: string) {
    if (mode === "enable") {
      const n = await ipc.masterEnable(password);
      setStatus(m.master_enabled({ count: n }));
    } else if (mode === "unlock") {
      await ipc.masterUnlock(password);
      setStatus(m.master_unlocked());
    } else {
      const n = await ipc.masterDisable(password);
      setStatus(m.master_disabled({ count: n }));
    }
    await this.load();
  }

  async lock() {
    await ipc.masterLock();
    await this.load();
  }
}

export const master = new Master();
