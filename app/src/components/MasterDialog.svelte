<script lang="ts">
  // Asks for the master password: to turn it on (typed twice), to unlock, to turn it off.
  import { master, type MasterMode } from "../lib/master.svelte";
  import { m } from "../paraglide/messages.js";

  let { mode, done }: { mode: MasterMode; done: (ok: boolean) => void } = $props();

  let password = $state("");
  let confirm = $state("");
  let error = $state("");
  let busy = $state(false);

  const title = $derived({ enable: m.master_title_enable(), unlock: m.master_title_unlock(), disable: m.master_title_disable() }[mode]);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (mode === "enable" && password !== confirm) return (error = m.master_mismatch());
    busy = true;
    error = "";
    try {
      await master.submit(mode, password);
      done(true);
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  function autofocus(node: HTMLElement) {
    node.focus();
  }
</script>

<div class="backdrop" role="presentation" onkeydown={(e) => e.key === "Escape" && done(false)}>
  <div id="master-dialog" class="dialog" role="dialog" aria-modal="true" aria-labelledby="master-dialog-title">
    <form class="form" onsubmit={submit}>
      <h3 id="master-dialog-title">{title}</h3>
      {#if mode === "enable"}<p class="hint">{m.master_hint_enable()}</p>{/if}
      {#if mode === "unlock"}<p class="hint">{m.master_hint_unlock()}</p>{/if}
      <label class="field">{m.master_field()}<input id="master-password" class="input" type="password" autocomplete="off" bind:value={password} use:autofocus /></label>
      {#if mode === "enable"}
        <label class="field">{m.master_field_confirm()}<input id="master-confirm" class="input" type="password" autocomplete="off" bind:value={confirm} /></label>
      {/if}
      {#if error}<p id="master-error" class="error" role="alert">{error}</p>{/if}
      <div class="actions">
        <span class="spacer"></span>
        <button id="btn-master-cancel" class="btn btn-secondary" type="button" onclick={() => done(false)}>{m.action_cancel()}</button>
        <button id="btn-master-ok" class="btn btn-primary" type="submit" disabled={busy || !password}>{title}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 110;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.5);
  }
  .dialog {
    width: 400px;
    padding: var(--space-4);
    background: var(--bg-100);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-window);
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  h3 {
    margin: 0;
    font: var(--text-h3);
  }
  .hint {
    margin: 0;
    color: var(--text-secondary);
  }
  .error {
    margin: 0;
    color: var(--danger);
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
