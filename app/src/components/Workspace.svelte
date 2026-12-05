<script lang="ts">
  // Tab bar and the terminal of the active tab (PaneHeader + canvas).
  import { onMount } from "svelte";
  import { IconCircleCheck, IconCircleX, IconRefresh, IconTerminal, IconUnplug, IconX } from "../lib/icons";
  import { tabs, type Tab, type TabState } from "../lib/tabs.svelte";
  import { m } from "../paraglide/messages.js";

  const STATE_ICON = {
    connected: { icon: IconCircleCheck, tone: "tone-success" },
    connecting: { icon: IconRefresh, tone: "tone-warning" },
    reconnecting: { icon: IconRefresh, tone: "tone-warning" },
    error: { icon: IconCircleX, tone: "tone-danger" },
    disconnected: { icon: IconUnplug, tone: "tone-muted" },
  } satisfies Record<TabState, unknown>;

  const STATE_WORD: Record<TabState, () => string> = {
    connected: m.status_connected,
    connecting: m.status_connecting,
    reconnecting: m.status_connecting,
    error: m.status_error,
    disconnected: m.status_idle,
  };

  // Moves the tab's own xterm element into this host. The terminal is never
  // created or destroyed here, so a re-render keeps its scrollback.
  function host(node: HTMLElement, tab: Tab) {
    node.appendChild(tab.el);
    tab.refit();
  }

  onMount(() => {
    const ro = new ResizeObserver(() => tabs.active?.refit());
    ro.observe(document.querySelector(".canvas")!);
    return () => ro.disconnect();
  });
</script>

<section class="center">
  <div id="tab-bar" class="tab-bar" role="tablist">
    {#each tabs.list as tab (tab.id)}
      {@const st = STATE_ICON[tab.state]}
      {@const StateIcon = st.icon}
      <div class="tab" class:active={tab === tabs.active} role="tab" tabindex="0" aria-selected={tab === tabs.active}
        onclick={() => tabs.activate(tab)}
        onkeydown={(e) => e.key === "Enter" && tabs.activate(tab)}
      >
        {#key tab.state}<span class={st.tone}><StateIcon size={16} /></span>{/key}
        <span class="tab-label">{tab.title}</span>
        <button class="tab-close" aria-label={m.tab_close()} title={m.tab_close()}
          onclick={(e) => { e.stopPropagation(); tabs.close(tab); }}
        >
          <IconX size={14} />
        </button>
      </div>
    {/each}
  </div>

  {#if tabs.active}
    {@const t = tabs.active}
    <div class="pane-header">
      <IconTerminal size={16} />
      <span class="mono-sm target">{t.target}</span>
      <span class="pane-state mono-sm {STATE_ICON[t.state].tone}"><span class="dot"></span>{STATE_WORD[t.state]()}</span>
    </div>
  {/if}

  <div id="terminal-area" class="canvas">
    {#each tabs.list as tab (tab.id)}
      <div class="host" class:hidden={tab !== tabs.active} use:host={tab}></div>
    {/each}
    {#if !tabs.list.length}
      <div class="placeholder caption">{m.terminal_empty()}</div>
    {/if}
  </div>
</section>

<style>
  .center {
    grid-area: center;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--bg-000);
  }
  .tab-bar {
    display: flex;
    height: 36px;
    flex-shrink: 0;
    background: var(--bg-100);
    border-bottom: 1px solid var(--border);
    overflow-x: auto;
  }
  .tab {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 220px;
    padding: 0 var(--space-2) 0 var(--space-3);
    border-right: 1px solid var(--border);
    color: var(--text-secondary);
    font: var(--text-label);
    cursor: pointer;
  }
  .tab:hover {
    background: var(--bg-200);
  }
  .tab.active {
    background: var(--bg-000);
    color: var(--text-primary);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .tab:focus-visible {
    outline-offset: -2px;
  }
  .tab-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tab-close {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .tab-close:hover {
    background: var(--bg-300);
    color: var(--text-primary);
  }
  .pane-header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: 32px;
    flex-shrink: 0;
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--border);
    color: var(--text-secondary);
  }
  .target {
    flex: 1;
    color: var(--text-primary);
  }
  .pane-state {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background: currentColor;
  }
  .canvas {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .host {
    position: absolute;
    inset: 0;
  }
  .host.hidden {
    display: none;
  }
  .placeholder {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }
</style>
