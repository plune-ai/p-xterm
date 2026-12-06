// Terminal tabs. Each tab owns one xterm.js instance that lives outside
// Svelte's rendering: the component only re-parents `tab.el`, so a re-render
// never recreates a terminal or drops its scrollback, and SSH output goes
// straight from the Tauri event to `term.write`.
import { Terminal, type ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { readTextFile } from "@tauri-apps/plugin-fs";
import { b64ToBytes, ipc, parseConnectError, strToB64, type ConnectArgs, type ConnectError } from "./ipc";
import { setStatus } from "./status.svelte";
import { master } from "./master.svelte";
import { cwd } from "./cwd.svelte";
import { m } from "../paraglide/messages.js";

export type TabState = "connecting" | "connected" | "reconnecting" | "disconnected" | "error";

// Waits between reconnect attempts after the connection drops.
const RECONNECT_DELAYS_MS = [1000, 2000, 4000];

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function terminalTheme(): ITheme {
  const v = (n: string) => cssVar(`--${n}`);
  return {
    background: v("terminal-bg"),
    foreground: v("terminal-fg"),
    cursor: v("terminal-cursor"),
    selectionBackground: v("terminal-selection"),
    black: v("ansi-black"),
    red: v("ansi-red"),
    green: v("ansi-green"),
    yellow: v("ansi-yellow"),
    blue: v("ansi-blue"),
    magenta: v("ansi-magenta"),
    cyan: v("ansi-cyan"),
    white: v("ansi-white"),
    brightBlack: v("ansi-bright-black"),
    brightRed: v("ansi-bright-red"),
    brightGreen: v("ansi-bright-green"),
    brightYellow: v("ansi-bright-yellow"),
    brightBlue: v("ansi-bright-blue"),
    brightMagenta: v("ansi-bright-magenta"),
    brightCyan: v("ansi-bright-cyan"),
    brightWhite: v("ansi-bright-white"),
  };
}

let tabSeq = 0;
let sessionSeq = 0;

export class Tab {
  readonly id = `tab-${++tabSeq}`;
  title = $state("");
  state = $state<TabState>("connecting");
  /** Shown in the pane header and the status bar, e.g. deploy@db:22. */
  target = $state("");

  readonly term: Terminal;
  readonly fit = new FitAddon();
  readonly el = document.createElement("div");
  sessionId: string | null = null;
  args: ConnectArgs | null = null;
  closing = false;
  exitCode: number | null = null;
  lastError = "";
  unlisten: UnlistenFn[] = [];

  constructor(title: string) {
    this.title = title;
    this.el.className = "term-container";
    this.term = new Terminal({
      cursorBlink: true,
      fontSize: 13,
      fontFamily: "'JetBrains Mono Variable', 'JetBrains Mono', 'Cascadia Mono', Consolas, monospace",
      theme: terminalTheme(),
    });
    this.term.loadAddon(this.fit);
    this.term.open(this.el);
    this.term.onData((data) => tabs.send(this, data));
    this.term.onResize(({ cols, rows }) => {
      if (this.state === "connected" && this.sessionId) ipc.sshResize(this.sessionId, cols, rows).catch(() => {});
    });
  }

  get connected() {
    return this.state === "connected";
  }

  refit() {
    try {
      this.fit.fit();
    } catch {
      /* hidden or not laid out yet */
    }
  }
}

// Returns the fingerprint to trust, or null when the user declines.
function askHostKeyTrust(err: ConnectError, target: string): string | null {
  const vars = { target, algorithm: err.algorithm ?? "", fingerprint: err.fingerprint ?? "" };
  if (err.kind === "host_key_unknown") return window.confirm(m.trust_unknown(vars)) ? err.fingerprint! : null;
  if (err.kind === "host_key_changed") return window.confirm(m.trust_changed(vars)) ? err.fingerprint! : null;
  return null;
}

export interface ConnectRequest {
  host: string;
  port: number;
  username: string;
  password: string | null;
  keyPath: string | null;
  passphrase: string | null;
  timeoutSecs: number;
  useAgent: boolean;
  remember: boolean;
}

class Tabs {
  list = $state<Tab[]>([]);
  active = $state<Tab | null>(null);
  broadcast = $state(false);

  activate(tab: Tab) {
    this.active = tab;
    requestAnimationFrame(() => {
      tab.refit();
      tab.term.focus();
    });
  }

  send(from: Tab, data: string) {
    const b64 = strToB64(data);
    const targets = this.broadcast ? this.list : [from];
    for (const t of targets) {
      if (t.connected && t.sessionId) {
        cwd.noteInput(t.id, data); // follow-terminal tracking of the SFTP panel
        ipc.sshWrite(t.sessionId, b64).catch((err) => setStatus(`ssh_write failed: ${err}`));
      }
    }
  }

  async close(tab: Tab) {
    tab.closing = true; // a closed tab must not reconnect
    cwd.forget(tab.id);
    if (tab.sessionId) {
      await ipc.sshDisconnect(tab.sessionId).catch((err) => setStatus(`ssh_disconnect failed: ${err}`));
    }
    for (const u of tab.unlisten) u();
    tab.term.dispose();
    const i = this.list.indexOf(tab);
    this.list = this.list.filter((t) => t !== tab);
    if (this.active === tab) {
      const next = this.list[Math.min(i, this.list.length - 1)];
      this.active = null;
      if (next) this.activate(next);
    }
  }

  async connect(req: ConnectRequest): Promise<Tab> {
    const title = req.username ? `${req.username}@${req.host}` : req.host;
    const tab = new Tab(title);
    tab.target = `${title}:${req.port}`;
    this.list = [...this.list, tab];
    this.activate(tab);
    tab.term.writeln(`\x1b[36mConnecting to ${tab.target}...\x1b[0m`);

    const args: ConnectArgs = {
      host: req.host,
      port: req.port,
      username: req.username,
      connect_timeout_secs: req.timeoutSecs || 10,
      use_agent: req.useAgent,
      remember_secret: req.remember,
    };
    if (req.password) args.password = req.password;
    if (req.passphrase) args.passphrase = req.passphrase;
    if (req.keyPath) {
      try {
        args.private_key_pem = await readTextFile(req.keyPath);
      } catch (err) {
        tab.term.writeln(`\x1b[31mCannot read key file "${req.keyPath}": ${err}\x1b[0m`);
        tab.state = "error";
        setStatus(m.key_read_failed({ error: String(err) }));
        return tab;
      }
    }
    tab.args = args;
    if (await this.attach(tab, true)) setStatus(m.connected_to({ title }));
    return tab;
  }

  // Opens a session for `tab` with `tab.args`. Returns true when connected.
  // Interactive: host-key dialogs may be shown. A reconnect is not interactive,
  // so a changed host key stops it instead of being trusted silently.
  private async attach(tab: Tab, interactive: boolean): Promise<boolean> {
    const args = tab.args!;
    // The id is ours, so we listen before connecting: no output is lost between
    // the backend's first event and the moment the listener is registered.
    const sessionId = `s${++sessionSeq}`;
    args.session_id = sessionId;

    tab.unlisten.push(
      await listen<string>(`ssh-data:${sessionId}`, (e) => tab.term.write(b64ToBytes(e.payload))),
      await listen<{ code?: number | null }>(`ssh-exit:${sessionId}`, (e) => {
        if (e.payload?.code != null) tab.exitCode = e.payload.code;
      }),
      await listen<{ clean?: boolean }>(`ssh-closed:${sessionId}`, (e) => {
        if (e.payload?.clean || tab.closing) {
          tab.state = "disconnected";
          const code = tab.exitCode != null ? ` exit code ${tab.exitCode}` : "";
          tab.term.writeln(`\r\n\x1b[33m[disconnected]${code}\x1b[0m`);
          return;
        }
        this.reconnect(tab);
      }),
    );

    for (;;) {
      try {
        await ipc.sshConnect(args);
        break;
      } catch (raw) {
        const err = parseConnectError(raw);
        // A saved password sealed by the master password: unlock, then try again.
        if (err.kind === "master_locked" && interactive && (await master.ask("unlock"))) continue;
        const trust = interactive ? askHostKeyTrust(err, `${args.host}:${args.port}`) : null;
        if (trust) {
          args.trust_fingerprint = trust;
          tab.term.writeln(`\x1b[36mTrusting ${err.algorithm} ${err.fingerprint}, reconnecting...\x1b[0m`);
          continue;
        }
        tab.lastError = err.message;
        if (interactive) {
          tab.state = "error";
          tab.term.writeln(`\x1b[31mConnection failed: ${err.message}\x1b[0m`);
          setStatus(m.connect_failed({ error: err.message }));
        }
        return false;
      }
    }
    // Recorded in known_hosts now; never carry a trust decision into a later reconnect.
    delete args.trust_fingerprint;

    tab.sessionId = sessionId;
    tab.state = "connected";
    tab.refit();
    ipc.sshResize(sessionId, tab.term.cols, tab.term.rows).catch(() => {});
    return true;
  }

  // The connection dropped without an exit status: try again with the same
  // credentials, keeping the terminal (and its scrollback).
  private async reconnect(tab: Tab) {
    tab.state = "reconnecting";
    for (const [i, delay] of RECONNECT_DELAYS_MS.entries()) {
      tab.term.writeln(
        `\r\n\x1b[33m[connection lost] reconnecting in ${delay / 1000}s (attempt ${i + 1}/${RECONNECT_DELAYS_MS.length})\x1b[0m`,
      );
      await new Promise((r) => setTimeout(r, delay));
      if (tab.closing) return;
      if (await this.attach(tab, false)) {
        tab.term.writeln(`\x1b[32m[reconnected]\x1b[0m`);
        setStatus(m.reconnected_to({ title: tab.title }));
        return;
      }
    }
    tab.state = "disconnected";
    tab.term.writeln(`\x1b[31m[disconnected] could not reconnect: ${tab.lastError}\x1b[0m`);
  }
}

export const tabs = new Tabs();
