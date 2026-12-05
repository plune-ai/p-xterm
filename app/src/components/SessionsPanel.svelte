<script lang="ts">
  import type { Component } from "svelte";
  import IconButton from "./IconButton.svelte";
  import {
    IconChevronDown,
    IconChevronRight,
    IconDownload,
    IconFolder,
    IconGlobe,
    IconInbox,
    IconMonitor,
    IconPlug,
    IconTerminal,
  } from "../lib/icons";
  import type { Kind, Session } from "../lib/ipc";
  import { sessions } from "../lib/sessions.svelte";
  import { m } from "../paraglide/messages.js";

  let { onOpen }: { onOpen: (s: Session) => void } = $props();

  // Connection types differ by icon and label, never by colour (design README).
  const KIND_ICON: Record<Kind, Component> = {
    ssh: IconTerminal,
    shell: IconTerminal,
    sftp: IconFolder,
    rdp: IconMonitor,
    vnc: IconMonitor,
    telnet: IconPlug,
    serial: IconPlug,
    browser: IconGlobe,
    other: IconInbox,
  };
  const KIND_LABEL: Record<Kind, string> = {
    ssh: "SSH",
    shell: "Shell",
    sftp: "SFTP",
    rdp: "RDP",
    vnc: "VNC",
    telnet: "Telnet",
    serial: "Serial",
    browser: "Web",
    other: "—",
  };

  interface Folder {
    name: string;
    path: string;
    folders: Folder[];
    sessions: Session[];
    count: number;
  }

  function buildTree(list: Session[]): Folder {
    const root: Folder = { name: "", path: "", folders: [], sessions: [], count: 0 };
    for (const s of list) {
      let node = root;
      node.count++;
      for (const part of s.folder.split("/").filter(Boolean)) {
        let next = node.folders.find((f) => f.name === part);
        if (!next) {
          next = { name: part, path: node.path ? `${node.path}/${part}` : part, folders: [], sessions: [], count: 0 };
          node.folders.push(next);
        }
        node = next;
        node.count++;
      }
      node.sessions.push(s);
    }
    const sort = (f: Folder) => {
      f.folders.sort((a, b) => a.name.localeCompare(b.name));
      f.sessions.sort((a, b) => a.name.localeCompare(b.name));
      f.folders.forEach(sort);
    };
    sort(root);
    return root;
  }

  const tree = $derived(buildTree(sessions.list));
  // Collapsed folder paths; everything is expanded by default.
  let collapsed = $state(new Set<string>());

  function toggle(path: string) {
    const next = new Set(collapsed);
    if (!next.delete(path)) next.add(path);
    collapsed = next;
  }
</script>

<aside class="sessions">
  <div class="header">
    <span class="overline">{m.sessions_title()}</span>
    <IconButton id="btn-import" label={m.sessions_import()} hint={m.sessions_import_hint()} onclick={() => sessions.importMobaxterm()}>
      <IconDownload size={16} />
    </IconButton>
  </div>

  <div id="session-tree" class="list" role="tree">
    {#if sessions.list.length === 0}
      <p class="empty caption">{m.sessions_empty()}</p>
    {:else}
      {@render folderBody(tree, 0)}
    {/if}
  </div>
</aside>

{#snippet folderBody(folder: Folder, depth: number)}
  {#each folder.folders as f (f.path)}
    {@const open = !collapsed.has(f.path)}
    <button class="group-header" style:padding-left="{8 + depth * 12}px" aria-expanded={open} onclick={() => toggle(f.path)}>
      {#if open}<IconChevronDown size={16} />{:else}<IconChevronRight size={16} />{/if}
      <span class="overline group-name">{f.name}</span>
      <span class="mono-sm count">{f.count}</span>
    </button>
    {#if open}{@render folderBody(f, depth + 1)}{/if}
  {/each}
  {#each folder.sessions as s (s.id)}
    {@const Icon = KIND_ICON[s.kind] ?? IconInbox}
    <button
      class="tree-session"
      role="treeitem"
      aria-selected="false"
      data-id={s.id}
      title="{s.name} ({s.kind})"
      style:padding-left="{8 + depth * 12}px"
      onclick={() => onOpen(s)}
    >
      <Icon size={16} />
      <span class="session-name">{s.name}</span>
      <span class="mono-sm kind">{KIND_LABEL[s.kind]}</span>
    </button>
  {/each}
{/snippet}

<style>
  .sessions {
    grid-area: side;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-100);
    border-right: 1px solid var(--border);
  }
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 36px;
    padding: 0 var(--space-1) 0 var(--space-3);
  }
  .list {
    flex: 1;
    overflow: auto;
    padding: 0 var(--space-2) var(--space-2);
  }
  .empty {
    padding: var(--space-3);
    margin: 0;
  }
  .group-header,
  .tree-session {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    height: 28px;
    padding-right: var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    text-align: left;
    cursor: pointer;
    color: var(--text-secondary);
  }
  .group-header:hover,
  .tree-session:hover {
    background: var(--bg-200);
  }
  .group-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count,
  .kind {
    color: var(--text-muted);
  }
  .session-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-primary);
    font: var(--text-body);
  }
</style>
