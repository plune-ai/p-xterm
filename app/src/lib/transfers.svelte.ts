// SFTP transfer queue. At most MAX_PARALLEL transfers run at once, the rest
// wait as "queued"; the backend reports progress over `sftp-transfer:{id}`
// events and a cancel flag per id (WBS 4.3.1).
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ipc, type SftpProgress } from "./ipc";

export const MAX_PARALLEL = 3;

export type TransferDir = "down" | "up";
export type TransferState = "queued" | "running" | "done" | "cancelled" | "error";

export interface Transfer {
  id: string;
  dir: TransferDir;
  sessionId: string;
  remote: string;
  local: string;
  state: TransferState;
  done: number;
  total: number;
  rate: number;
  error: string;
}

let seq = 0;

class Transfers {
  list = $state<Transfer[]>([]);
  private unlisten = new Map<string, UnlistenFn>();

  enqueue(dir: TransferDir, sessionId: string, remote: string, local: string): Transfer {
    const t: Transfer = {
      id: `t${Date.now()}-${++seq}`,
      dir,
      sessionId,
      remote,
      local,
      state: "queued",
      done: 0,
      total: 0,
      rate: 0,
      error: "",
    };
    this.list = [...this.list, t];
    void this.pump();
    return t;
  }

  private async pump() {
    let running = this.list.filter((t) => t.state === "running").length;
    for (const t of this.list) {
      if (running >= MAX_PARALLEL) break;
      if (t.state !== "queued") continue;
      running++;
      void this.start(t);
    }
  }

  private async start(t: Transfer) {
    t.state = "running";
    this.unlisten.set(
      t.id,
      await listen<SftpProgress>(`sftp-transfer:${t.id}`, (e) => {
        t.done = e.payload.done;
        t.total = e.payload.total;
        t.rate = e.payload.rate;
        // The invoke result is authoritative for the final state; the event
        // only keeps the bar moving.
      }),
    );
    try {
      if (t.dir === "down") await ipc.sftpDownload(t.sessionId, t.id, t.remote, t.local);
      else await ipc.sftpUpload(t.sessionId, t.id, t.local, t.remote);
      t.state = "done";
      if (t.total === 0) t.total = t.done;
    } catch (err) {
      t.state = String(err) === "cancelled" ? "cancelled" : "error";
      t.error = String(err);
    } finally {
      this.unlisten.get(t.id)?.();
      this.unlisten.delete(t.id);
      void this.pump();
    }
  }

  cancel(id: string) {
    const t = this.list.find((t) => t.id === id);
    if (!t) return;
    if (t.state === "queued") t.state = "cancelled";
    else if (t.state === "running") ipc.sftpTransferCancel(id).catch(() => {});
  }

  clearFinished() {
    this.list = this.list.filter((t) => t.state === "queued" || t.state === "running");
  }
}

export const transfers = new Transfers();
