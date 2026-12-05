<script lang="ts">
  import { tick, type Component } from "svelte";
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
    IconSearch,
    IconStar,
    IconTerminal,
  } from "../lib/icons";
  import type { Kind, Session } from "../lib/ipc";
  import { sessions } from "../lib/sessions.svelte";
  import { setStatus } from "../lib/status.svelte";
  import { buildTree, filterSessions, pinned, recent, type Folder } from "../lib/tree";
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

  // Search
  let searchOpen = $state(false);
  let query = $state("");
  const filtering = $derived(query.trim().length > 0);
  const visible = $derived(filterSessions(sessions.list, query));
  const tree = $derived(buildTree(visible));
  const pinnedList = $derived(filtering ? [] : pinned(sessions.list));
  const recentList = $derived(filtering ? [] : recent(sessions.list));

  async function toggleSearch() {
    searchOpen = !searchOpen;
    if (!searchOpen) query = "";
    else {
      await tick();
      document.getElementById("session-filter")?.focus();
    }
  }

  // Folders and groups: expanded unless collapsed; a search shows everything.
  let collapsed = $state(new Set<string>());
  const isOpen = (key: string) => filtering || !collapsed.has(key);
  function toggle(key: string) {
    const next = new Set(collapsed);
    if (!next.delete(key)) next.add(key);
    collapsed = next;
  }

  // Selection, inline rename, context menu
  let selected = $state<string | null>(null);
  let renaming = $state<string | null>(null);
  let menu = $state<{ s: Session; x: number; y: number } | null>(null);

  function openMenu(s: Session, x: number, y: number) {
    selected = s.id;
    menu = { s, x: Math.min(x, window.innerWidth - 248), y: Math.min(y, window.innerHeight - 200) };
  }

  async function startRename(s: Session) {
    menu = null;
    renaming = s.id;
    await tick();
    const input = document.querySelector<HTMLInputElement>(".rename-input");
    input?.focus();
    input?.select();
  }

  function finishRename(s: Session, value: string, save: boolean) {
    if (renaming !== s.id) return;
    renaming = null;
    const name = value.trim();
    if (save && name && name !== s.name) sessions.edit(s.id, { name });
  }

  function act(action: "connect" | "rename" | "duplicate" | "pin" | "delete", s: Session) {
    menu = null;
    if (action === "connect") onOpen(s);
    else if (action === "rename") startRename(s);
    else if (action === "duplicate") sessions.duplicate(s.id);
    else if (action === "pin") sessions.edit(s.id, { pinned: !s.pinned });
    else sessions.remove(s.id);
  }

  function rowKey(e: KeyboardEvent, s: Session) {
    if (renaming) return;
    if (e.key === "F2") act("rename", s);
    else if (e.key === "Delete") act("delete", s);
    else if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) {
      e.preventDefault();
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      openMenu(s, r.left + 24, r.bottom);
    }
  }

  // Drag a row onto a folder header (or the top-level zone) to move it.
  // Pointer events, not HTML5 drag and drop: on Windows that needs the
  // window's native file drop turned off, which SFTP upload will want.
  let drag = $state<{ s: Session; x: number; y: number; active: boolean; target: string | null } | null>(null);
  let swallowClick = false;

  function pointerDown(e: PointerEvent, s: Session) {
    if (e.button !== 0 || renaming) return;
    drag = { s, x: e.clientX, y: e.clientY, active: false, target: null };
  }

  function pointerMove(e: PointerEvent) {
    if (!drag) return;
    if (!drag.active && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return;
    drag.active = true;
    const zone = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-drop]");
    drag.target = zone ? zone.dataset.drop! : null;
  }

  function pointerUp() {
    if (!drag) return;
    const { s, active, target } = drag;
    drag = null;
    if (!active) return;
    swallowClick = true; // the click that ends a drag is not an «open»
    setTimeout(() => (swallowClick = false));
    if (target === null || target === s.folder) return;
    sessions.edit(s.id, { folder: target }).then((ok) => {
      if (ok) setStatus(m.moved_to({ name: s.name, folder: target || m.top_level() }));
    });
  }

  function clickRow(s: Session) {
    if (swallowClick) return;
    selected = s.id;
    onOpen(s);
  }
</script>

<svelte:window
  onpointermove={pointerMove}
  onpointerup={pointerUp}
  onkeydown={(e) => e.key === "Escape" && ((menu = null), drag && (drag = null))}
  onpointerdown={(e) => menu && !(e.target as Element).closest(".menu") && (menu = null)}
/>

<aside class="sessions" class:dragging={drag?.active}>
  <div class="header">
    <span class="overline">{m.sessions_title()}</span>
    <span class="tools">
      <IconButton id="btn-search" label={m.search()} hint={m.search_hint()} pressed={searchOpen} onclick={toggleSearch}>
        <IconSearch size={16} />
      </IconButton>
      <IconButton id="btn-import" label={m.sessions_import()} hint={m.sessions_import_hint()} onclick={() => sessions.importMobaxterm()}>
        <IconDownload size={16} />
      </IconButton>
    </span>
  </div>

  {#if searchOpen}
    <div class="search">
      <IconSearch size={16} />
      <input
        id="session-filter"
        class="search-input"
        placeholder={m.search_placeholder()}
        aria-label={m.search()}
        bind:value={query}
        onkeydown={(e) => e.key === "Escape" && toggleSearch()}
      />
    </div>
  {/if}

  <div id="session-tree" class="list" role="tree">
    {#if sessions.list.length === 0}
      <p class="empty caption">{m.sessions_empty()}</p>
    {:else if filtering && visible.length === 0}
      <p class="empty caption">{m.filter_empty()}</p>
    {:else}
      {#if pinnedList.length}
        {@render group("@pinned", m.group_pinned(), pinnedList)}
      {/if}
      {#if recentList.length}
        {@render group("@recent", m.group_recent(), recentList)}
      {/if}
      {@render folderBody(tree, 0)}
    {/if}
  </div>

  {#if drag?.active}
    <!-- An overlay, not part of the list: showing it must not shift the rows under the pointer. -->
    <div class="drop-root caption" class:over={drag.target === ""} data-drop="">{m.drop_root()}</div>
  {/if}

  {#if sessions.undo}
    <div class="undo" role="status">
      <span class="undo-text">{m.deleted({ name: sessions.undo.name })}</span>
      <button id="btn-undo" class="btn btn-ghost undo-btn" onclick={() => sessions.restore()}>{m.undo()}</button>
    </div>
  {/if}
</aside>

{#if menu}
  {@const s = menu.s}
  <div class="menu" role="menu" aria-label={m.session_actions({ name: s.name })} style:left="{menu.x}px" style:top="{menu.y}px">
    <button class="menu-item" role="menuitem" onclick={() => act("connect", s)}>{m.menu_connect()}</button>
    <button class="menu-item" role="menuitem" onclick={() => act("rename", s)}>{m.menu_rename()}<span class="kbd-hint mono-sm">F2</span></button>
    <button class="menu-item" role="menuitem" onclick={() => act("duplicate", s)}>{m.menu_duplicate()}</button>
    <button class="menu-item" role="menuitem" onclick={() => act("pin", s)}>{s.pinned ? m.menu_unpin() : m.menu_pin()}</button>
    <div class="menu-sep" role="separator"></div>
    <button class="menu-item danger" role="menuitem" onclick={() => act("delete", s)}>{m.menu_delete()}<span class="kbd-hint mono-sm">Del</span></button>
  </div>
{/if}

{#snippet group(key: string, title: string, list: Session[])}
  {@const open = isOpen(key)}
  <button class="group-header" style:padding-left="8px" aria-expanded={open} onclick={() => toggle(key)}>
    {#if open}<IconChevronDown size={16} />{:else}<IconChevronRight size={16} />{/if}
    <span class="overline group-name">{title}</span>
    <span class="mono-sm count">{list.length}</span>
  </button>
  {#if open}
    {#each list as s (s.id)}{@render row(s, 1, key)}{/each}
  {/if}
{/snippet}

{#snippet folderBody(folder: Folder, depth: number)}
  {#each folder.folders as f (f.path)}
    {@const open = isOpen(f.path)}
    <button
      class="group-header"
      class:over={drag?.active && drag.target === f.path}
      style:padding-left="{8 + depth * 12}px"
      aria-expanded={open}
      data-drop={f.path}
      onclick={() => toggle(f.path)}
    >
      {#if open}<IconChevronDown size={16} />{:else}<IconChevronRight size={16} />{/if}
      <span class="overline group-name">{f.name}</span>
      <span class="mono-sm count">{f.count}</span>
    </button>
    {#if open}{@render folderBody(f, depth + 1)}{/if}
  {/each}
  {#each folder.sessions as s (s.id)}{@render row(s, depth, "tree")}{/each}
{/snippet}

{#snippet row(s: Session, depth: number, where: string)}
  {@const Icon = KIND_ICON[s.kind] ?? IconInbox}
  {#if renaming === s.id && where === "tree"}
    <div class="tree-session renaming" style:padding-left="{8 + depth * 12}px">
      <Icon size={16} />
      <input
        class="rename-input"
        value={s.name}
        aria-label={m.rename_label({ name: s.name })}
        onkeydown={(e) => {
          if (e.key === "Enter") finishRename(s, e.currentTarget.value, true);
          if (e.key === "Escape") finishRename(s, "", false);
        }}
        onblur={(e) => finishRename(s, e.currentTarget.value, true)}
      />
    </div>
  {:else}
    <button
      class="tree-session"
      class:selected={selected === s.id}
      class:dragged={drag?.active && drag.s.id === s.id}
      role="treeitem"
      aria-selected={selected === s.id}
      data-id={s.id}
      data-where={where}
      title="{s.name} ({s.kind})"
      style:padding-left="{8 + depth * 12}px"
      onclick={() => clickRow(s)}
      onpointerdown={(e) => pointerDown(e, s)}
      oncontextmenu={(e) => { e.preventDefault(); openMenu(s, e.clientX, e.clientY); }}
      onkeydown={(e) => rowKey(e, s)}
    >
      <Icon size={16} />
      <span class="session-name">{s.name}</span>
      {#if s.pinned && where === "tree"}<span class="pin"><IconStar size={12} /></span>{/if}
      <span class="mono-sm kind">{KIND_LABEL[s.kind]}</span>
    </button>
  {/if}
{/snippet}

<style>
  .sessions {
    grid-area: side;
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-100);
    border-right: 1px solid var(--border);
  }
  .sessions.dragging {
    cursor: grabbing;
  }
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 36px;
    padding: 0 var(--space-1) 0 var(--space-3);
  }
  .tools {
    display: flex;
    gap: var(--space-1);
  }
  .search {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 var(--space-2) var(--space-2);
    padding: 0 var(--space-2);
    height: 30px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-200);
    color: var(--text-muted);
  }
  .search:focus-within {
    border-color: var(--accent);
  }
  .search-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    outline: none;
    font: var(--text-body);
    color: var(--text-primary);
    user-select: text;
  }
  .search-input::placeholder {
    color: var(--text-muted);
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
  .tree-session.selected {
    background: var(--bg-300);
  }
  .tree-session.selected .kind {
    color: var(--text-secondary);
  }
  .tree-session.dragged {
    opacity: 0.5;
  }
  .group-header.over,
  .drop-root.over {
    background: var(--accent-subtle);
    box-shadow: inset 0 0 0 1px var(--accent);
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
  .pin {
    display: inline-flex;
    color: var(--accent);
  }
  .session-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-primary);
    font: var(--text-body);
  }
  .rename-input {
    flex: 1;
    min-width: 0;
    height: 24px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--accent);
    background: var(--bg-200);
    color: var(--text-primary);
    font: var(--text-body);
    user-select: text;
    outline: none;
  }
  .drop-root {
    position: absolute;
    left: var(--space-2);
    right: var(--space-2);
    bottom: var(--space-2);
    z-index: 5;
    background: var(--bg-200);
    padding: var(--space-2);
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-sm);
    text-align: center;
  }
  .undo {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-2);
    padding: 0 var(--space-1) 0 var(--space-3);
    min-height: 36px;
    background: var(--bg-200);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .undo-text {
    flex: 1;
    font: var(--text-caption);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .undo-btn {
    color: var(--accent);
    height: 28px;
  }
  .menu {
    position: fixed;
    z-index: 80;
    width: 232px;
    padding: var(--space-1);
    background: var(--bg-200);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-popover);
  }
  .menu-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    height: 28px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    font: var(--text-body);
    text-align: left;
    cursor: pointer;
  }
  .menu-item:hover {
    background: var(--bg-300);
  }
  .menu-item.danger {
    color: var(--danger);
  }
  .kbd-hint {
    color: var(--text-secondary);
  }
  .menu-sep {
    height: 1px;
    margin: var(--space-1) 0;
    background: var(--border);
  }
</style>
