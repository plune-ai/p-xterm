<script lang="ts">
  import { IconDownload, IconFolder, IconFileText, IconUpload } from "../lib/icons";
  import { ipc, type SftpEntry } from "../lib/ipc";
  import { setStatus } from "../lib/status.svelte";
  import { tabs } from "../lib/tabs.svelte";
  import { m } from "../paraglide/messages.js";

  let path = $state("/");
  let listedPath = $state("/");
  let entries = $state<SftpEntry[]>([]);
  let selected = $state<string | null>(null);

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

  async function download() {
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    if (!selected) return setStatus(m.sftp_select_file());
    const remote = join(listedPath, selected);
    const local = window.prompt(m.sftp_local_dest(), selected);
    if (!local) return;
    try {
      await ipc.sftpDownload(id, remote, local);
      setStatus(m.sftp_downloaded({ remote, local }));
    } catch (err) {
      setStatus(m.sftp_failed({ op: "sftp_download", error: String(err) }));
    }
  }

  async function upload() {
    const id = sessionId();
    if (!id) return setStatus(m.sftp_no_session());
    const local = window.prompt(m.sftp_local_src(), "");
    if (!local) return;
    const remote = window.prompt(m.sftp_remote_dest(), join(listedPath, local.split(/[\\/]/).pop()!));
    if (!remote) return;
    try {
      await ipc.sftpUpload(id, local, remote);
      setStatus(m.sftp_uploaded({ local, remote }));
    } catch (err) {
      setStatus(m.sftp_failed({ op: "sftp_upload", error: String(err) }));
    }
  }
</script>

<aside id="sftp-panel" class="sftp">
  <div class="header">
    <span class="overline">{m.sftp_title()}</span>
    <span class="mono-sm label">{tabs.active?.connected ? tabs.active.target : ""}</span>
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
            class:selected={selected === e.name}
            onclick={() => (selected = e.name)}
            ondblclick={() => { if (e.is_dir) { path = join(listedPath, e.name); list(); } }}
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
  <div class="actions">
    <button id="btn-sftp-download" class="btn btn-ghost" onclick={download}><IconDownload size={16} />{m.sftp_download()}</button>
    <button id="btn-sftp-upload" class="btn btn-ghost" onclick={upload}><IconUpload size={16} />{m.sftp_upload()}</button>
  </div>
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
</style>
