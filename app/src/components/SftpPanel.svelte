<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import {
    IconCircleCheck,
    IconCircleX,
    IconDownload,
    IconFolder,
    IconFolderPlus,
    IconFileText,
    IconSquareTerminal,
    IconUpload,
    IconX,
  } from "../lib/icons";
  import { ipc, type SftpEntry } from "../lib/ipc";
  import { setStatus } from "../lib/status.svelte";
  import { tabs } from "../lib/tabs.svelte";
  import { cwd } from "../lib/cwd.svelte";
  import { transfers, type Transfer } from "../lib/transfers.svelte";
  import { m } from "../paraglide/messages.js";

  let path = $state("/");
  let listedPath = $state("/");
  let entries = $state<SftpEntry[]>([]);
  let selected = $state<string | null>(null);
  let follow = $state(false);
  let menu = $state<{ e: SftpEntry; x: number; y: number } | null>(null);
  let panelEl: HTMLElement;

  const sessionId = () => (tabs.active?.connected ? tabs.active.sessionId : null);

  function join(dir: string, name: string) {
    return !dir || dir === "/" ? `/${name}` : `${dir.replace(/\/$/, "")}/${name}`;
  }

  function formatSize(n?: number | null) {
    if (n == null) return "";
    if (n < 1024) return `${n} B`;
    if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
    if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
    return `${(n / 1024 ** 3).toFixed(2)} GB`;
  }

  async function list() {
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    const p = path.trim() || "/";
    try {
      const result = await ipc.sftpList(id, p);
      entries = result.sort((a, b) => (a.is_dir !== b.is_dir ? (a.is_dir ? -1 : 1) : a.name.localeCompare(b.name)));
      listedPath = p;
      selected = null;
      setStatus(m.sftp_listed({ path: p }));
    } catch (err) {
      setStatus(m.sftp_failed({ op: "sftp_list", error: String(err) }));
    }
  }

  // Follow-terminal (WBS 4.3.3): the tracked directory of the active tab
  // drives the listing. Home is resolved once per tab through the SFTP
  // channel — the remote shell is never probed.
  $effect(() => {
    const t = tabs.active;
    if (!follow || !t?.connected || !t.sessionId) return;
    const info = cwd.byTab[t.id];
    if (info?.home == null) {
      const sid = t.sessionId;
      const tabId = t.id;
      ipc.sftpHome(sid).then((home) => cwd.setHome(tabId, home)).catch(() => {});
      return;
    }
    const dir = info.cwd ?? info.home;
    if (dir && dir !== listedPath) {
      path = dir;
      void list();
    }
  });

  function download() {
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    if (!selected) return setStatus(m.sftp_select_file());
    const remote = join(listedPath, selected);
    const local = window.prompt(m.sftp_local_dest(), selected);
    if (!local) return;
    transfers.enqueue("down", id, remote, local);
  }

  function upload() {
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    const local = window.prompt(m.sftp_local_src(), "");
    if (!local) return;
    const remote = join(listedPath, local.split(/[\\/]/).pop()!);
    transfers.enqueue("up", id, remote, local);
  }

  // Native file drop from the OS = upload into the listed directory. The
  // webview reports drops window-wide, so only drops inside the panel count.
  onMount(() => {
    let unlisten: UnlistenFn | undefined;
    getCurrentWebview()
      .onDragDropEvent(async (event) => {
        if (event.payload.type !== "drop") return;
        const rect = panelEl.getBoundingClientRect();
        const scale = await getCurrentWindow().scaleFactor();
        const x = event.payload.position.x / scale;
        const y = event.payload.position.y / scale;
        if (x < rect.left || x > rect.right || y < rect.top || y > rect.bottom) return;
        const id = sessionId();
        if (!id) return setStatus(m.sftp_no_session());
        for (const p of event.payload.paths) {
          const name = p.split(/[\\/]/).pop()!;
          transfers.enqueue("up", id, join(listedPath, name), p);
        }
      })
      .then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  // --- File operations (WBS 4.3.4) ---

  function openMenu(e: SftpEntry, clientX: number, clientY: number) {
    selected = e.name;
    menu = { e, x: Math.min(clientX, window.innerWidth - 220), y: Math.min(clientY, window.innerHeight - 140) };
  }

  async function op(act: "rename" | "chmod" | "delete", e: SftpEntry) {
    menu = null;
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    const remote = join(listedPath, e.name);
    try {
      if (act === "rename") {
        const name = window.prompt(m.sftp_rename_to({ name: e.name }), e.name);
        if (!name || name === e.name) return;
        await ipc.sftpRename(id, remote, join(listedPath, name));
      } else if (act === "chmod") {
        const raw = window.prompt(m.sftp_chmod_prompt({ name: e.name }), "644");
        if (!raw) return;
        const mode = parseInt(raw, 8);
        if (Number.isNaN(mode) || mode < 0 || mode > 0o7777) return setStatus(m.sftp_failed({ op: "chmod", error: raw }));
        await ipc.sftpChmod(id, remote, mode);
      } else {
        const question = e.is_dir ? m.sftp_delete_dir_confirm({ path: remote }) : m.sftp_delete_confirm({ path: remote });
        if (!window.confirm(question)) return;
        await ipc.sftpRemove(id, remote, e.is_dir);
      }
      await list();
    } catch (err) {
      setStatus(m.sftp_failed({ op: act, error: String(err) }));
    }
  }

  async function mkdir() {
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    const name = window.prompt(m.sftp_folder_name(), "");
    if (!name) return;
    try {
      await ipc.sftpMkdir(id, join(listedPath, name));
      await list();
    } catch (err) {
      setStatus(m.sftp_failed({ op: "mkdir", error: String(err) }));
    }
  }

  function onRowKeydown(event: KeyboardEvent, e: SftpEntry) {
    if (event.key === "F2") void op("rename", e);
    else if (event.key === "Delete") void op("delete", e);
  }

  function transferLabel(t: Transfer) {
    return t.dir === "down" ? `${t.remote} → ${t.local}` : `${t.local} → ${t.remote}`;
  }

  function transferMeta(t: Transfer): { text: string; cls: string } {
    if (t.state === "running") {
      const total = t.total > 0 ? ` / ${formatSize(t.total)}` : "";
      return { text: `${formatSize(t.done)}${total} · ${formatSize(t.rate)}/s`, cls: "" };
    }
    if (t.state === "queued") return { text: m.sftp_queued(), cls: "" };
    if (t.state === "done") return { text: `${formatSize(t.done)} · ${m.sftp_transfer_done()}`, cls: "ok" };
    if (t.state === "cancelled") return { text: m.sftp_cancelled(), cls: "err" };
    return { text: t.error, cls: "err" };
  }
</script>

<aside
  id="sftp-panel"
  class="sftp"
  bind:this={panelEl}
  onpointerdown={(e) => menu && !(e.target as Element).closest(".menu") && (menu = null)}
>
  <div class="header">
    <span class="overline">{m.sftp_title()}</span>
    <span class="mono-sm label">{tabs.active?.connected ? tabs.active.target : ""}</span>
    <button
      id="sftp-follow"
      class="follow"
      class:on={follow}
      title={m.sftp_follow_hint()}
      aria-pressed={follow}
      onclick={() => (follow = !follow)}
    >
      <IconSquareTerminal size={16} />
      <span>{m.sftp_follow()}</span>
      <span class="switch" class:switch-on={follow}></span>
    </button>
  </div>
  <form class="path-row" onsubmit={(e) => { e.preventDefault(); list(); }}>
    <input id="sftp-path" class="input mono" bind:value={path} placeholder={m.sftp_path()} aria-label={m.sftp_path()} />
    <button id="btn-sftp-list" class="btn btn-secondary" type="submit">{m.sftp_list()}</button>
  </form>
  <div class="listing">
    <table>
      <thead>
        <tr><th>{m.sftp_col_name()}</th><th>{m.sftp_col_type()}</th><th class="num">{m.sftp_col_size()}</th></tr>
      </thead>
      <tbody id="sftp-tbody">
        {#each entries as e (e.name)}
          <tr
            class="sftp-row"
            class:selected={selected === e.name}
            data-name={e.name}
            data-dir={e.is_dir}
            tabindex="0"
            onclick={() => (selected = e.name)}
            ondblclick={() => { if (e.is_dir) { path = join(listedPath, e.name); list(); } }}
            oncontextmenu={(ev) => { ev.preventDefault(); openMenu(e, ev.clientX, ev.clientY); }}
            onkeydown={(ev) => onRowKeydown(ev, e)}
          >
            <td class="name">
              {#if e.is_dir}<IconFolder size={16} />{:else}<IconFileText size={16} />{/if}
              {e.name}
            </td>
            <td>{e.is_dir ? m.sftp_dir() : m.sftp_file()}</td>
            <td class="num mono-sm">{e.is_dir ? "" : formatSize(e.size)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {#if menu}
    <div class="menu" role="menu" style:left="{menu.x}px" style:top="{menu.y}px">
      <button class="menu-item" role="menuitem" onclick={() => op("rename", menu!.e)}>
        {m.sftp_menu_rename()}<span class="kbd-hint mono-sm">F2</span>
      </button>
      <button class="menu-item" role="menuitem" onclick={() => op("chmod", menu!.e)}>{m.sftp_menu_chmod()}</button>
      <div class="menu-sep" role="separator"></div>
      <button class="menu-item danger" role="menuitem" onclick={() => op("delete", menu!.e)}>
        {m.sftp_menu_delete()}<span class="kbd-hint mono-sm">Del</span>
      </button>
    </div>
  {/if}
  <div class="actions">
    <button id="btn-sftp-download" class="btn btn-ghost" onclick={download}><IconDownload size={16} />{m.sftp_download()}</button>
    <button id="btn-sftp-upload" class="btn btn-ghost" onclick={upload}><IconUpload size={16} />{m.sftp_upload()}</button>
    <button id="btn-sftp-mkdir" class="btn btn-ghost" title={m.sftp_new_folder()} aria-label={m.sftp_new_folder()} onclick={mkdir}>
      <IconFolderPlus size={16} />
    </button>
  </div>
  {#if transfers.list.length > 0}
    <div id="sftp-transfers" class="transfers">
      <div class="transfers-head">
        <span class="overline">{m.sftp_transfers()}</span>
        <button id="btn-transfers-clear" class="clear" onclick={() => transfers.clearFinished()}>{m.sftp_clear_done()}</button>
      </div>
      {#each transfers.list as t (t.id)}
        {@const meta = transferMeta(t)}
        <div class="transfer" data-state={t.state}>
          <span class="t-icon" class:t-accent={t.state === "running"} class:t-ok={t.state === "done"} class:t-err={t.state === "error" || t.state === "cancelled"}>
            {#if t.state === "done"}<IconCircleCheck size={16} />
            {:else if t.state === "error" || t.state === "cancelled"}<IconCircleX size={16} />
            {:else if t.dir === "down"}<IconDownload size={16} />
            {:else}<IconUpload size={16} />{/if}
          </span>
          <div class="t-main">
            <div class="t-name">{transferLabel(t)}</div>
            {#if t.state === "running" && t.total > 0}
              <div class="bar"><i style:width="{Math.min(100, (t.done / t.total) * 100)}%"></i></div>
            {/if}
            <div class="t-meta {meta.cls}">{meta.text}</div>
          </div>
          {#if t.state === "queued" || t.state === "running"}
            <button class="t-cancel" title={m.sftp_cancel_transfer()} aria-label={m.sftp_cancel_transfer()} onclick={() => transfers.cancel(t.id)}>
              <IconX size={16} />
            </button>
          {:else}
            <span></span>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</aside>

<style>
  .sftp {
    grid-area: dock;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-100);
    border-left: 1px solid var(--border);
  }
  .header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: 36px;
    padding: 0 var(--space-3);
  }
  .label {
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }
  .follow {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
    font-size: 12px;
    flex: none;
  }
  .follow:hover {
    color: var(--text-primary);
  }
  .switch {
    width: 28px;
    height: 16px;
    border-radius: var(--radius-full);
    background: var(--bg-300);
    position: relative;
    flex: none;
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: var(--radius-full);
    background: var(--text-secondary);
  }
  .switch-on {
    background: var(--accent);
    box-shadow: var(--glow-accent);
  }
  .switch-on::after {
    left: auto;
    right: 2px;
    background: var(--on-accent);
  }
  .path-row {
    display: flex;
    gap: var(--space-2);
    padding: 0 var(--space-3) var(--space-2);
  }
  .path-row .input {
    flex: 1;
    min-width: 0;
  }
  .listing {
    flex: 1;
    overflow: auto;
    padding: 0 var(--space-2);
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    font: var(--text-overline);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
    text-align: left;
    height: 28px;
    padding: 0 var(--space-2);
  }
  td {
    height: 26px;
    padding: 0 var(--space-2);
    color: var(--text-secondary);
    white-space: nowrap;
  }
  td.name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-primary);
  }
  .num {
    text-align: right;
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover td {
    background: var(--bg-200);
  }
  tbody tr.selected td {
    background: var(--bg-300);
  }
  .actions {
    display: flex;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-top: 1px solid var(--border);
  }
  .menu {
    position: fixed;
    z-index: 30;
    width: 208px;
    background: var(--bg-200);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-popover);
    padding: var(--space-1);
  }
  .menu-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    height: 28px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 13px;
    color: var(--text-primary);
  }
  .menu-item:hover {
    background: var(--bg-300);
  }
  .menu-item.danger {
    color: var(--danger);
  }
  .menu-sep {
    height: 1px;
    margin: var(--space-1) 6px;
    background: var(--border);
  }
  .kbd-hint {
    color: var(--text-muted);
  }
  .transfers {
    border-top: 1px solid var(--border);
    max-height: 40%;
    overflow: auto;
  }
  .transfers-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    padding: 0 var(--space-3);
  }
  .clear {
    font-size: 12px;
    color: var(--text-secondary);
  }
  .clear:hover {
    color: var(--text-primary);
  }
  .transfer {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    align-items: center;
    gap: var(--space-2);
    min-height: 40px;
    padding: var(--space-1) var(--space-3);
  }
  .transfer + .transfer {
    border-top: 1px solid var(--border);
  }
  .t-icon {
    display: flex;
    align-items: center;
    color: var(--text-secondary);
  }
  .t-accent {
    color: var(--accent);
  }
  .t-ok {
    color: var(--success);
  }
  .t-err {
    color: var(--danger);
  }
  .t-main {
    min-width: 0;
  }
  .t-name {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t-meta {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t-meta.ok {
    color: var(--success);
  }
  .t-meta.err {
    color: var(--danger);
  }
  .bar {
    height: 3px;
    margin-top: 5px;
    border-radius: 2px;
    background: var(--bg-300);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    box-shadow: var(--glow-accent);
  }
  .t-cancel {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
  }
  .t-cancel:hover {
    background: var(--bg-300);
    color: var(--text-primary);
  }
</style>
