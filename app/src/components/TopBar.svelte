<script lang="ts">
  import IconButton from "./IconButton.svelte";
  import { IconCircleCheck, IconCircleX, IconFolderOpen, IconPlus, IconRefresh, IconSend, IconSquareTerminal } from "../lib/icons";
  import { tabs } from "../lib/tabs.svelte";
  import { m } from "../paraglide/messages.js";

  let { onNewSsh, sftpOpen = $bindable() }: { onNewSsh: () => void; sftpOpen: boolean } = $props();

  const counts = $derived({
    connected: tabs.list.filter((t) => t.state === "connected").length,
    connecting: tabs.list.filter((t) => t.state === "connecting" || t.state === "reconnecting").length,
    error: tabs.list.filter((t) => t.state === "error").length,
  });
</script>

<header class="top-bar">
  <span class="mark"><IconSquareTerminal size={16} /></span>
  <span class="name">{m.app_name()}</span>

  {#if tabs.list.length}
    <span class="divider"></span>
    {#if counts.connected}<span class="chip mono-sm tone-success"><IconCircleCheck size={16} />{m.count_connected({ count: counts.connected })}</span>{/if}
    {#if counts.connecting}<span class="chip mono-sm tone-warning"><IconRefresh size={16} />{m.count_connecting({ count: counts.connecting })}</span>{/if}
    {#if counts.error}<span class="chip mono-sm tone-danger"><IconCircleX size={16} />{m.count_error({ count: counts.error })}</span>{/if}
  {/if}

  <span class="spacer"></span>

  <IconButton id="btn-new-ssh" label={m.new_ssh()} hint={m.new_ssh_hint()} accent onclick={onNewSsh}>
    <IconPlus size={16} />
  </IconButton>
  <IconButton
    id="btn-broadcast"
    label={m.broadcast()}
    hint={m.broadcast_hint()}
    pressed={tabs.broadcast}
    onclick={() => (tabs.broadcast = !tabs.broadcast)}
  >
    <IconSend size={16} />
  </IconButton>
  <IconButton
    id="btn-sftp-toggle"
    label={m.sftp_toggle()}
    hint={m.sftp_toggle_hint()}
    pressed={sftpOpen}
    tipAlign="end"
    onclick={() => (sftpOpen = !sftpOpen)}
  >
    <IconFolderOpen size={16} />
  </IconButton>
</header>

<style>
  .top-bar {
    grid-area: top;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: 44px;
    padding: 0 var(--space-3);
    background: var(--bg-100);
    border-bottom: 1px solid var(--border);
  }
  .mark {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-glow);
    color: var(--accent);
  }
  .name {
    font: var(--text-label);
    font-weight: 600;
  }
  .divider {
    width: 1px;
    height: 16px;
    background: var(--border);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .spacer {
    flex: 1;
  }
</style>
