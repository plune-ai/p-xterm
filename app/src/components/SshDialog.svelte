<script lang="ts">
  // Dialog: title, form, actions. Opened empty or from a saved session.
  import { untrack } from "svelte";
  import { ipc, type Session } from "../lib/ipc";
  import { setStatus } from "../lib/status.svelte";
  import type { ConnectRequest } from "../lib/tabs.svelte";
  import { m } from "../paraglide/messages.js";

  let {
    prefill,
    onConnect,
    onClose,
  }: {
    prefill: Session | null;
    onConnect: (req: ConnectRequest, savedId: string | null) => void;
    onClose: () => void;
  } = $props();

  // The form starts from the saved session; later edits stay local.
  const start = untrack(() => prefill);
  let host = $state(start?.host ?? "");
  let port = $state(start?.port ?? 22);
  let username = $state(start?.user ?? "");
  let password = $state("");
  let keyPath = $state(start?.key_path ?? "");
  let passphrase = $state("");
  let timeout = $state(10);
  let useAgent = $state(false);
  let remember = $state(false);

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!host.trim()) return setStatus(m.host_required());
    onConnect(
      {
        host: host.trim(),
        port: Number(port) || 22,
        username: username.trim(),
        password: password || null,
        keyPath: keyPath.trim() || null,
        passphrase: passphrase || null,
        timeoutSecs: Number(timeout) || 10,
        useAgent,
        remember,
      },
      start?.id ?? null,
    );
  }

  async function forget() {
    const target = `${username.trim()}@${host.trim()}:${Number(port) || 22}`;
    try {
      await ipc.secretForget(username.trim(), host.trim(), Number(port) || 22);
      setStatus(m.forgot_ok({ target }));
    } catch (err) {
      setStatus(m.forgot_failed({ error: String(err) }));
    }
  }

  function autofocus(node: HTMLElement) {
    node.focus();
  }
</script>

<div class="backdrop" role="presentation" onkeydown={(e) => e.key === "Escape" && onClose()}>
  <div id="ssh-dialog" class="dialog" role="dialog" aria-modal="true" aria-labelledby="ssh-dialog-title">
  <form class="form" onsubmit={submit}>
    <h3 id="ssh-dialog-title">{m.dialog_ssh_title()}</h3>
    <div class="grid">
      <label class="field host">{m.field_host()}<input id="ssh-host" class="input mono" bind:value={host} use:autofocus /></label>
      <label class="field">{m.field_port()}<input id="ssh-port" class="input mono" type="number" min="1" max="65535" bind:value={port} /></label>
      <label class="field wide">{m.field_username()}<input id="ssh-username" class="input mono" bind:value={username} /></label>
      <label class="field wide">{m.field_password()}<input id="ssh-password" class="input" type="password" bind:value={password} /></label>
      <label class="field wide">{m.field_key()}<input id="ssh-key" class="input mono" bind:value={keyPath} /></label>
      <label class="field wide">{m.field_passphrase()}<input id="ssh-passphrase" class="input" type="password" bind:value={passphrase} /></label>
      <label class="field">{m.field_timeout()}<input id="ssh-timeout" class="input mono" type="number" min="1" max="120" bind:value={timeout} /></label>
    </div>
    <label class="check"><input id="ssh-agent" type="checkbox" bind:checked={useAgent} />{m.field_agent()}</label>
    <label class="check"><input id="ssh-remember" type="checkbox" bind:checked={remember} />{m.field_remember()}</label>
    <div class="actions">
      <button id="btn-ssh-forget" class="btn btn-ghost" type="button" title={m.action_forget_hint()} onclick={forget}>{m.action_forget()}</button>
      <span class="spacer"></span>
      <button id="btn-ssh-cancel" class="btn btn-secondary" type="button" onclick={onClose}>{m.action_cancel()}</button>
      <button id="btn-ssh-connect" class="btn btn-primary" type="submit">{m.action_connect()}</button>
    </div>
  </form>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.5);
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .dialog {
    width: 480px;
    padding: var(--space-4);
    background: var(--bg-100);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-window);
  }
  h3 {
    margin: 0;
    font: var(--text-h3);
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 120px;
    gap: var(--space-3);
  }
  .wide {
    grid-column: 1 / -1;
  }
  .actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
  .spacer {
    flex: 1;
  }
</style>
