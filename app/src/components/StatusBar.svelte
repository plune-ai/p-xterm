<script lang="ts">
  import { status } from "../lib/status.svelte";
  import { tabs } from "../lib/tabs.svelte";
  import { m } from "../paraglide/messages.js";

  const active = $derived(tabs.list.filter((t) => t.connected).length);
  const current = $derived(tabs.active);
</script>

<footer id="status-bar" class="status-bar mono-sm">
  {#if current}
    <span class="item" class:tone-success={current.connected}>
      <span class="dot"></span>{current.connected ? m.status_connected() : m.status_idle()}
    </span>
    <span class="item">SSH {current.target}</span>
  {/if}
  <span id="status-message" class="message">{status.message}</span>
  {#if tabs.broadcast}<span id="status-broadcast" class="item accent">{m.broadcast_on()}</span>{/if}
  <span id="status-sessions" class="item">{m.active_sessions({ count: active })}</span>
</footer>

<style>
  .status-bar {
    grid-area: status;
    display: flex;
    align-items: center;
    gap: var(--space-4);
    height: 24px;
    padding: 0 var(--space-3);
    background: var(--bg-100);
    border-top: 1px solid var(--border);
    color: var(--text-secondary);
    white-space: nowrap;
  }
  .item {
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
  .message {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .accent {
    color: var(--accent);
  }
</style>
