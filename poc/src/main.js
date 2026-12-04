import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readTextFile } from "@tauri-apps/plugin-fs";

/* ------------------------------------------------------------------ */
/* Base64 helpers (chunk-safe Uint8Array <-> base64)                   */
/* ------------------------------------------------------------------ */

const B64_CHUNK = 8192;

function b64ToBytes(b64) {
  const bin = atob(b64);
  const len = bin.length;
  const bytes = new Uint8Array(len);
  for (let i = 0; i < len; i += B64_CHUNK) {
    const end = Math.min(i + B64_CHUNK, len);
    for (let j = i; j < end; j++) bytes[j] = bin.charCodeAt(j);
  }
  return bytes;
}

function bytesToB64(bytes) {
  let bin = "";
  for (let i = 0; i < bytes.length; i += B64_CHUNK) {
    const chunk = bytes.subarray(i, i + B64_CHUNK);
    bin += String.fromCharCode.apply(null, chunk);
  }
  return btoa(bin);
}

function strToB64(str) {
  return bytesToB64(new TextEncoder().encode(str));
}

/* ------------------------------------------------------------------ */
/* DOM refs                                                            */
/* ------------------------------------------------------------------ */

const $ = (id) => document.getElementById(id);

const tabBar = $("tab-bar");
const terminalArea = $("terminal-area");
const terminalPlaceholder = $("terminal-placeholder");
const sessionTree = $("session-tree");
const statusSessions = $("status-sessions");
const statusBroadcast = $("status-broadcast");
const statusMessage = $("status-message");
const broadcastCheckbox = $("broadcast-checkbox");
const sshDialog = $("ssh-dialog");
const sftpPathInput = $("sftp-path");
const sftpTbody = $("sftp-tbody");
const sftpSessionLabel = $("sftp-session-label");

let statusTimer = null;
function setStatus(msg, sticky = false) {
  statusMessage.textContent = msg;
  if (statusTimer) clearTimeout(statusTimer);
  if (!sticky) {
    statusTimer = setTimeout(() => {
      statusMessage.textContent = "";
    }, 8000);
  }
}

/* ------------------------------------------------------------------ */
/* Tab / session manager                                               */
/* ------------------------------------------------------------------ */

let tabs = [];
let activeTab = null;
let tabSeq = 0;

const sshForm = {
  host: $("ssh-host"),
  port: $("ssh-port"),
  username: $("ssh-username"),
  password: $("ssh-password"),
  key: $("ssh-key"),
  passphrase: $("ssh-passphrase"),
  timeout: $("ssh-timeout"),
  agent: $("ssh-agent"),
  remember: $("ssh-remember"),
};

function updateStatusBar() {
  const active = tabs.filter((t) => t.connected).length;
  statusSessions.textContent =
    active === 1 ? "1 active session" : `${active} active sessions`;
  statusBroadcast.classList.toggle("hidden", !broadcastCheckbox.checked);
}

broadcastCheckbox.addEventListener("change", updateStatusBar);

function createTab(title) {
  const id = `tab-${++tabSeq}`;
  const term = new Terminal({
    cursorBlink: true,
    fontSize: 13,
    fontFamily: "'Cascadia Mono', Consolas, 'Courier New', monospace",
    theme: {
      background: "#1e1e1e",
      foreground: "#d4d4d4",
    },
  });
  const fit = new FitAddon();
  term.loadAddon(fit);

  const container = document.createElement("div");
  container.className = "term-container";
  terminalArea.appendChild(container);
  term.open(container);

  const tabEl = document.createElement("div");
  tabEl.className = "tab";
  const label = document.createElement("span");
  label.className = "tab-label";
  label.textContent = title;
  const closeBtn = document.createElement("span");
  closeBtn.className = "tab-close";
  closeBtn.textContent = "\u00d7";
  closeBtn.title = "Close tab";
  tabEl.appendChild(label);
  tabEl.appendChild(closeBtn);
  tabBar.appendChild(tabEl);

  const tab = {
    id,
    title,
    term,
    fit,
    container,
    tabEl,
    label,
    sessionId: null,
    connected: false,
    unlisteners: [],
  };
  tabs.push(tab);

  tabEl.addEventListener("click", () => activateTab(tab));
  closeBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    closeTab(tab);
  });

  // Keyboard input -> ssh_write (broadcast or single session).
  term.onData((data) => {
    const dataB64 = strToB64(data);
    if (broadcastCheckbox.checked) {
      for (const t of tabs) {
        if (t.connected && t.sessionId) {
          invoke("ssh_write", { session_id: t.sessionId, data_b64: dataB64 }).catch(
            (err) => setStatus(`ssh_write failed: ${err}`)
          );
        }
      }
    } else if (tab.connected && tab.sessionId) {
      invoke("ssh_write", { session_id: tab.sessionId, data_b64: dataB64 }).catch(
        (err) => setStatus(`ssh_write failed: ${err}`)
      );
    }
  });

  // Resize -> ssh_resize.
  term.onResize(({ cols, rows }) => {
    if (tab.connected && tab.sessionId) {
      invoke("ssh_resize", { session_id: tab.sessionId, cols, rows }).catch(() => {});
    }
  });

  activateTab(tab);
  return tab;
}

function activateTab(tab) {
  activeTab = tab;
  for (const t of tabs) {
    t.tabEl.classList.toggle("active", t === tab);
    t.container.classList.toggle("active", t === tab);
  }
  terminalPlaceholder.classList.add("hidden");
  requestAnimationFrame(() => {
    tab.fit.fit();
    tab.term.focus();
  });
  sftpSessionLabel.textContent = tab.sessionId ? tab.title : "";
  updateStatusBar();
}

async function disconnectTab(tab) {
  if (tab.sessionId) {
    try {
      await invoke("ssh_disconnect", { session_id: tab.sessionId });
    } catch (err) {
      setStatus(`ssh_disconnect failed: ${err}`);
    }
  }
}

async function closeTab(tab) {
  tab.closing = true; // a closed tab must not reconnect
  await disconnectTab(tab);
  for (const u of tab.unlisteners) {
    try {
      u();
    } catch (_) {}
  }
  tab.term.dispose();
  tab.container.remove();
  tab.tabEl.remove();
  tabs = tabs.filter((t) => t !== tab);
  if (activeTab === tab) {
    activeTab = null;
    if (tabs.length > 0) {
      activateTab(tabs[tabs.length - 1]);
    } else {
      terminalPlaceholder.classList.remove("hidden");
      sftpSessionLabel.textContent = "";
    }
  }
  updateStatusBar();
}

/* ------------------------------------------------------------------ */
/* SSH connect + event wiring                                          */
/* ------------------------------------------------------------------ */

let sessionCounter = 0;

function parseConnectError(raw) {
  try {
    const e = JSON.parse(String(raw));
    if (e && e.kind) return e;
  } catch (_) {}
  return { kind: "error", message: String(raw) };
}

// Returns the fingerprint to trust, or null when the user declines.
async function askHostKeyTrust(err, host, port) {
  if (err.kind === "host_key_unknown") {
    const ok = window.confirm(
      `First connection to ${host}:${port}.\n\n` +
        `Server key: ${err.algorithm}\n${err.fingerprint}\n\n` +
        `Check this fingerprint with the server's administrator. Trust it and connect?`
    );
    return ok ? err.fingerprint : null;
  }
  if (err.kind === "host_key_changed") {
    const ok = window.confirm(
      `WARNING: THE HOST KEY OF ${host}:${port} HAS CHANGED.\n\n` +
        `Someone may be intercepting this connection (man-in-the-middle). ` +
        `It can also be a reinstalled server.\n\n` +
        `New key: ${err.algorithm}\n${err.fingerprint}\n\n` +
        `Replace the stored key and connect? Choose Cancel unless you know why it changed.`
    );
    return ok ? err.fingerprint : null;
  }
  return null;
}

async function connectSsh({ host, port, username, password, keyPath, passphrase, timeoutSecs, useAgent, remember }) {
  const title = username ? `${username}@${host}` : host;
  const tab = createTab(title);
  tab.term.writeln(`\x1b[36mConnecting to ${title}:${port}...\x1b[0m`);

  const args = {
    host,
    port,
    username,
    connect_timeout_secs: timeoutSecs || 10,
    use_agent: !!useAgent,
    remember_secret: !!remember,
  };
  if (password) args.password = password;
  if (passphrase) args.passphrase = passphrase;
  if (keyPath) {
    try {
      args.private_key_pem = await readTextFile(keyPath);
    } catch (err) {
      tab.term.writeln(`\x1b[31mCannot read key file "${keyPath}": ${err}\x1b[0m`);
      setStatus(`Cannot read key file: ${err}`);
      return tab;
    }
  }

  tab.args = args;
  if (!(await attachSession(tab, { interactive: true }))) return tab;
  setStatus(`Connected: ${title}`);
  if (activeTab !== tab) activateTab(tab);
  return tab;
}

// Waits between reconnect attempts after the connection drops.
const RECONNECT_DELAYS_MS = [1000, 2000, 4000];

// Opens a session for `tab` with `tab.args`. Returns true when connected.
// Interactive: host-key dialogs may be shown. A reconnect is not interactive,
// so a changed host key stops it instead of being trusted silently.
async function attachSession(tab, { interactive }) {
  const args = tab.args;
  // The id is ours, so we listen before connecting: no output is lost between
  // the backend's first event and the moment the listener is registered.
  const sessionId = `s${++sessionCounter}`;
  args.session_id = sessionId;

  const u1 = await listen(`ssh-data:${sessionId}`, (event) => {
    try {
      tab.term.write(b64ToBytes(event.payload));
    } catch (err) {
      console.error("ssh-data decode failed", err);
    }
  });
  const u2 = await listen(`ssh-exit:${sessionId}`, (event) => {
    const code = event.payload && event.payload.code;
    if (code !== undefined && code !== null) tab.exitCode = code;
  });
  const u3 = await listen(`ssh-closed:${sessionId}`, (event) => {
    tab.connected = false;
    updateStatusBar();
    if ((event.payload && event.payload.clean) || tab.closing) {
      tab.tabEl.classList.add("disconnected");
      const code = tab.exitCode;
      tab.term.writeln(
        `\r\n\x1b[33m[disconnected]${code !== undefined && code !== null ? ` exit code ${code}` : ""}\x1b[0m`
      );
      return;
    }
    reconnect(tab);
  });
  tab.unlisteners.push(u1, u2, u3);

  for (;;) {
    try {
      await invoke("ssh_connect", { config: args });
      break;
    } catch (raw) {
      const err = parseConnectError(raw);
      const trust = interactive ? await askHostKeyTrust(err, args.host, args.port) : null;
      if (trust) {
        args.trust_fingerprint = trust;
        tab.term.writeln(`\x1b[36mTrusting ${err.algorithm} ${err.fingerprint}, reconnecting...\x1b[0m`);
        continue;
      }
      tab.lastError = err.message;
      if (interactive) {
        tab.term.writeln(`\x1b[31mConnection failed: ${err.message}\x1b[0m`);
        setStatus(`ssh_connect failed: ${err.message}`);
      }
      return false;
    }
  }
  // Recorded in known_hosts now; never carry a trust decision into a later reconnect.
  delete args.trust_fingerprint;

  tab.sessionId = sessionId;
  tab.connected = true;
  tab.tabEl.classList.remove("disconnected");
  tab.fit.fit();
  invoke("ssh_resize", { session_id: sessionId, cols: tab.term.cols, rows: tab.term.rows }).catch(() => {});
  updateStatusBar();
  return true;
}

// The connection dropped without an exit status: try again with the same
// credentials, keeping the terminal (and its scrollback).
async function reconnect(tab) {
  tab.tabEl.classList.add("reconnecting");
  for (const [i, delay] of RECONNECT_DELAYS_MS.entries()) {
    tab.term.writeln(
      `\r\n\x1b[33m[connection lost] reconnecting in ${delay / 1000}s (attempt ${i + 1}/${RECONNECT_DELAYS_MS.length})\x1b[0m`
    );
    await new Promise((r) => setTimeout(r, delay));
    if (tab.closing) return;
    if (await attachSession(tab, { interactive: false })) {
      tab.tabEl.classList.remove("reconnecting");
      tab.term.writeln(`\x1b[32m[reconnected]\x1b[0m`);
      setStatus(`Reconnected: ${tab.title}`);
      return;
    }
  }
  tab.tabEl.classList.remove("reconnecting");
  tab.tabEl.classList.add("disconnected");
  tab.term.writeln(`\x1b[31m[disconnected] could not reconnect: ${tab.lastError}\x1b[0m`);
}

/* ------------------------------------------------------------------ */
/* New SSH dialog                                                      */
/* ------------------------------------------------------------------ */

function openSshDialog(prefill) {
  dialogSessionId = (prefill && prefill.id) || null;
  sshForm.host.value = (prefill && prefill.host) || "";
  sshForm.port.value = (prefill && prefill.port) || 22;
  sshForm.username.value = (prefill && prefill.user) || "";
  sshForm.password.value = "";
  sshForm.key.value = (prefill && prefill.key_path) || "";
  sshForm.passphrase.value = "";
  sshDialog.classList.remove("hidden");
  sshForm.host.focus();
}

function closeSshDialog() {
  sshDialog.classList.add("hidden");
}

$("btn-new-ssh").addEventListener("click", () => openSshDialog(null));
$("btn-ssh-cancel").addEventListener("click", closeSshDialog);
$("btn-ssh-forget").addEventListener("click", async () => {
  const host = sshForm.host.value.trim();
  const port = parseInt(sshForm.port.value, 10) || 22;
  const username = sshForm.username.value.trim();
  try {
    await invoke("secret_forget", { username, host, port });
    setStatus(`Forgot the saved password for ${username}@${host}:${port}`);
  } catch (err) {
    setStatus(`Could not forget the saved password: ${err}`);
  }
});
$("btn-ssh-connect").addEventListener("click", () => {
  const host = sshForm.host.value.trim();
  const port = parseInt(sshForm.port.value, 10) || 22;
  const username = sshForm.username.value.trim();
  const password = sshForm.password.value || null;
  const keyPath = sshForm.key.value.trim() || null;
  const passphrase = sshForm.passphrase.value || null;
  const timeoutSecs = parseInt(sshForm.timeout.value, 10) || 10;
  const useAgent = sshForm.agent.checked;
  const remember = sshForm.remember.checked;
  if (!host) {
    setStatus("Host is required");
    return;
  }
  closeSshDialog();
  const savedId = dialogSessionId;
  connectSsh({ host, port, username, password, keyPath, passphrase, timeoutSecs, useAgent, remember }).then((tab) => {
    if (savedId && tab && tab.connected) invoke("session_touch", { id: savedId }).catch(() => {});
  });
});

/* ------------------------------------------------------------------ */
/* Saved sessions (sessions.json via pxterm-store) and MobaXterm import  */
/* ------------------------------------------------------------------ */

let savedSessions = [];
// The saved session the SSH dialog was opened from, if any (for «Recent»).
let dialogSessionId = null;

async function loadSessions() {
  try {
    savedSessions = await invoke("sessions_list");
  } catch (err) {
    savedSessions = [];
    setStatus(`${err}`);
  }
  renderSessionTree(savedSessions);
}

$("btn-import").addEventListener("click", async () => {
  const path = prompt("Path to MobaXterm sessions file (.ini / .mxtsessions):", "");
  if (!path) return;
  const master = prompt("Master password (leave empty if none):", "");
  const savePasswords = window.confirm(
    "Save the SSH passwords found in this file to the system keychain?\n\n" +
      "They are never written to PXterm's own files. Cancel imports the sessions only."
  );
  let r;
  try {
    r = await invoke("sessions_import", { path, master_password: master || null, save_passwords: savePasswords });
  } catch (err) {
    setStatus(`Import failed: ${err}`);
    return;
  }
  await loadSessions();
  let msg = `Imported ${r.added} session(s), ${r.skipped} already there`;
  if (savePasswords) msg += `; ${r.passwords_saved} password(s) saved to the keychain`;
  if (r.passwords_not_decrypted) msg += `, ${r.passwords_not_decrypted} could not be decrypted`;
  setStatus(msg);
});

function renderSessionTree(sessions) {
  sessionTree.innerHTML = "";
  if (sessions.length === 0) {
    sessionTree.innerHTML = '<div class="tree-empty">No saved sessions. Import from MobaXterm or press New SSH.</div>';
    return;
  }
  const root = { children: {}, sessions: [] };
  for (const s of sessions) {
    let node = root;
    for (const p of (s.folder || "").split("/").filter(Boolean)) {
      if (!node.children[p]) node.children[p] = { children: {}, sessions: [] };
      node = node.children[p];
    }
    node.sessions.push(s);
  }
  buildFolder(sessionTree, root);
}

function buildFolder(containerEl, node) {
  for (const name of Object.keys(node.children).sort()) {
    const folderEl = document.createElement("div");
    folderEl.className = "tree-folder";
    const nameEl = document.createElement("div");
    nameEl.className = "tree-folder-name";
    nameEl.textContent = name;
    folderEl.appendChild(nameEl);
    containerEl.appendChild(folderEl);
    buildFolder(folderEl, node.children[name]);
  }
  for (const s of [...node.sessions].sort((a, b) => a.name.localeCompare(b.name))) {
    const el = document.createElement("div");
    el.className = "tree-session";
    el.dataset.id = s.id;
    el.title = `${s.name} (${s.kind})`;
    const typeLabel = document.createElement("span");
    typeLabel.className = "stype";
    typeLabel.textContent = `[${s.kind}] `;
    el.appendChild(typeLabel);
    el.appendChild(document.createTextNode(s.name));
    el.addEventListener("click", () => {
      if (s.kind !== "ssh" && s.kind !== "sftp") {
        setStatus(`${s.name}: ${s.kind} sessions cannot be opened in PXterm yet`);
        return;
      }
      openSshDialog(s);
    });
    containerEl.appendChild(el);
  }
}

loadSessions();

/* ------------------------------------------------------------------ */
/* SFTP panel                                                          */
/* ------------------------------------------------------------------ */

let sftpSelectedName = null;

function activeSessionId() {
  return activeTab && activeTab.connected && activeTab.sessionId
    ? activeTab.sessionId
    : null;
}

function joinRemote(dir, name) {
  if (!dir || dir === "/") return `/${name}`;
  return dir.replace(/\/$/, "") + "/" + name;
}

$("btn-sftp-list").addEventListener("click", async () => {
  const sessionId = activeSessionId();
  if (!sessionId) {
    setStatus("No active SSH session for SFTP");
    return;
  }
  const path = sftpPathInput.value.trim() || "/";
  try {
    const entries = await invoke("sftp_list", { session_id: sessionId, path });
    renderSftpListing(entries, path);
    setStatus(`SFTP: listed ${path}`);
  } catch (err) {
    setStatus(`sftp_list failed: ${err}`);
  }
});

function renderSftpListing(entries, currentPath) {
  sftpTbody.innerHTML = "";
  sftpSelectedName = null;
  const sorted = [...entries].sort((a, b) => {
    if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
    return a.name.localeCompare(b.name);
  });
  for (const e of sorted) {
    const tr = document.createElement("tr");
    if (e.is_dir) tr.className = "dir";
    const tdName = document.createElement("td");
    tdName.textContent = e.name;
    const tdType = document.createElement("td");
    tdType.textContent = e.is_dir ? "dir" : "file";
    const tdSize = document.createElement("td");
    tdSize.textContent = e.is_dir ? "" : formatSize(e.size);
    tr.appendChild(tdName);
    tr.appendChild(tdType);
    tr.appendChild(tdSize);
    tr.addEventListener("click", () => {
      for (const row of sftpTbody.querySelectorAll("tr")) {
        row.classList.remove("selected");
      }
      tr.classList.add("selected");
      sftpSelectedName = e.name;
    });
    tr.addEventListener("dblclick", () => {
      if (e.is_dir) {
        sftpPathInput.value = joinRemote(currentPath, e.name);
        $("btn-sftp-list").click();
      }
    });
    sftpTbody.appendChild(tr);
  }
}

function formatSize(n) {
  if (n === null || n === undefined) return "";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

$("btn-sftp-download").addEventListener("click", async () => {
  const sessionId = activeSessionId();
  if (!sessionId) {
    setStatus("No active SSH session for SFTP");
    return;
  }
  if (!sftpSelectedName) {
    setStatus("Select a file in the SFTP listing first");
    return;
  }
  const remote = joinRemote(sftpPathInput.value.trim() || "/", sftpSelectedName);
  const local = prompt("Local destination path:", `C:\\${sftpSelectedName}`);
  if (!local) return;
  try {
    await invoke("sftp_download", { session_id: sessionId, remote, local });
    setStatus(`Downloaded ${remote} -> ${local}`);
  } catch (err) {
    setStatus(`sftp_download failed: ${err}`);
  }
});

$("btn-sftp-upload").addEventListener("click", async () => {
  const sessionId = activeSessionId();
  if (!sessionId) {
    setStatus("No active SSH session for SFTP");
    return;
  }
  const local = prompt("Local file path to upload:", "");
  if (!local) return;
  const baseName = local.split(/[\\/]/).pop();
  const defaultRemote = joinRemote(sftpPathInput.value.trim() || "/", baseName);
  const remote = prompt("Remote destination path:", defaultRemote);
  if (!remote) return;
  try {
    await invoke("sftp_upload", { session_id: sessionId, local, remote });
    setStatus(`Uploaded ${local} -> ${remote}`);
  } catch (err) {
    setStatus(`sftp_upload failed: ${err}`);
  }
});

/* ------------------------------------------------------------------ */
/* Global resize                                                       */
/* ------------------------------------------------------------------ */

window.addEventListener("resize", () => {
  if (activeTab) {
    try {
      activeTab.fit.fit();
    } catch (_) {}
  }
});

updateStatusBar();
