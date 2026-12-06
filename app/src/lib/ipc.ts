// Typed wrappers over the Tauri commands of src-tauri.
import { invoke } from "@tauri-apps/api/core";

const B64_CHUNK = 8192;

export function b64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

export function strToB64(str: string): string {
  const bytes = new TextEncoder().encode(str);
  let bin = "";
  for (let i = 0; i < bytes.length; i += B64_CHUNK) {
    bin += String.fromCharCode(...bytes.subarray(i, i + B64_CHUNK));
  }
  return btoa(bin);
}

export type Kind = "ssh" | "sftp" | "telnet" | "serial" | "rdp" | "vnc" | "shell" | "browser" | "other";

/** One saved session, as pxterm-store writes it (docs/session-format.md). */
export interface Session {
  id: string;
  name: string;
  folder: string;
  kind: Kind;
  host?: string | null;
  port?: number | null;
  user?: string | null;
  key_path?: string | null;
  tags: string[];
  pinned: boolean;
  created: number;
  modified: number;
  last_used?: number | null;
  /** Protocol settings and the original import record; kept as is. */
  options?: Record<string, unknown>;
}

export interface ConnectArgs {
  session_id?: string;
  host: string;
  port: number;
  username: string;
  password?: string;
  passphrase?: string;
  private_key_pem?: string;
  connect_timeout_secs: number;
  use_agent: boolean;
  remember_secret: boolean;
  trust_fingerprint?: string;
}

export interface ConnectError {
  kind: string;
  message: string;
  algorithm?: string;
  fingerprint?: string;
}

export function parseConnectError(raw: unknown): ConnectError {
  try {
    const e = JSON.parse(String(raw));
    if (e && e.kind) return e;
  } catch {
    /* not a structured error */
  }
  return { kind: "error", message: String(raw) };
}

export interface ImportResult {
  added: number;
  skipped: number;
  passwords_saved: number;
  passwords_not_decrypted: number;
}

export interface SftpEntry {
  name: string;
  is_dir: boolean;
  size?: number | null;
}

export const ipc = {
  sshConnect: (config: ConnectArgs) => invoke<void>("ssh_connect", { config }),
  sshWrite: (session_id: string, data_b64: string) => invoke<void>("ssh_write", { session_id, data_b64 }),
  sshResize: (session_id: string, cols: number, rows: number) => invoke<void>("ssh_resize", { session_id, cols, rows }),
  sshDisconnect: (session_id: string) => invoke<void>("ssh_disconnect", { session_id }),
  secretForget: (username: string, host: string, port: number) => invoke<void>("secret_forget", { username, host, port }),
  sessionsList: () => invoke<Session[]>("sessions_list"),
  sessionsImport: (path: string, master_password: string | null, save_passwords: boolean) =>
    invoke<ImportResult>("sessions_import", { path, master_password, save_passwords }),
  sessionsImportPutty: () => invoke<ImportResult>("sessions_import_putty"),
  sshConfigSuggestions: () => invoke<{ session: Session; exists: boolean }[]>("ssh_config_suggestions"),
  sessionsAdd: (sessions: Session[]) => invoke<ImportResult>("sessions_add", { sessions }),
  masterStatus: () => invoke<{ enabled: boolean; unlocked: boolean }>("master_status"),
  masterEnable: (password: string) => invoke<number>("master_enable", { password }),
  masterUnlock: (password: string) => invoke<void>("master_unlock", { password }),
  masterLock: () => invoke<void>("master_lock"),
  masterDisable: (password: string) => invoke<number>("master_disable", { password }),
  sessionTouch: (id: string) => invoke<void>("session_touch", { id }),
  sessionEdit: (id: string, patch: { name?: string; folder?: string; pinned?: boolean }) =>
    invoke<Session>("session_edit", { id, name: patch.name ?? null, folder: patch.folder ?? null, pinned: patch.pinned ?? null }),
  sessionDuplicate: (id: string) => invoke<Session | null>("session_duplicate", { id }),
  sessionDelete: (id: string) => invoke<Session | null>("session_delete", { id }),
  sessionRestore: (session: Session) => invoke<void>("session_restore", { session }),
  sftpList: (session_id: string, path: string) => invoke<SftpEntry[]>("sftp_list", { session_id, path }),
  sftpHome: (session_id: string) => invoke<string>("sftp_home", { session_id }),
  sftpMkdir: (session_id: string, path: string) => invoke<void>("sftp_mkdir", { session_id, path }),
  sftpRename: (session_id: string, from: string, to: string) => invoke<void>("sftp_rename", { session_id, from, to }),
  sftpRemove: (session_id: string, path: string, is_dir: boolean) =>
    invoke<void>("sftp_remove", { session_id, path, is_dir }),
  sftpChmod: (session_id: string, path: string, mode: number) => invoke<void>("sftp_chmod", { session_id, path, mode }),
  sftpDownload: (session_id: string, transfer_id: string, remote: string, local: string) =>
    invoke<void>("sftp_download", { session_id, transfer_id, remote, local }),
  sftpUpload: (session_id: string, transfer_id: string, local: string, remote: string) =>
    invoke<void>("sftp_upload", { session_id, transfer_id, local, remote }),
  sftpTransferCancel: (transfer_id: string) => invoke<void>("sftp_transfer_cancel", { transfer_id }),
};

export interface SftpProgress {
  state: "running" | "done" | "cancelled" | "error";
  done: number;
  total: number;
  rate: number;
}
