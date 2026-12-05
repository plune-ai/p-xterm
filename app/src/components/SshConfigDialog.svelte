<script lang="ts">
  // Suggestions from ~/.ssh/config (WBS 4.2.3.4): pick the hosts to add.
  import { untrack } from "svelte";
  import type { Session } from "../lib/ipc";
  import { sessions } from "../lib/sessions.svelte";
  import { m } from "../paraglide/messages.js";

  let { found }: { found: { session: Session; exists: boolean }[] } = $props();

  // New hosts start ticked; saved ones cannot be picked (the import would skip them).
  let picked = $state(untrack(() => found.map((f) => !f.exists)));
  const count = $derived(picked.filter(Boolean).length);

  function submit(e: SubmitEvent) {
    e.preventDefault();
    sessions.addPicked(found.filter((_, i) => picked[i]).map((f) => f.session));
  }
</script>

<div class="backdrop" role="presentation" onkeydown={(e) => e.key === "Escape" && sessions.addPicked([])}>
  <div id="ssh-config-dialog" class="dialog" role="dialog" aria-modal="true" aria-labelledby="ssh-config-title">
    <form class="form" onsubmit={submit}>
      <h3 id="ssh-config-title">{m.ssh_config_title()}</h3>
      <p class="hint">{m.ssh_config_hint()}</p>
      <ul class="list">
        {#each found as f, i (f.session.name)}
          <li>
            <label class="check" class:muted={f.exists}>
              <input type="checkbox" data-host={f.session.name} bind:checked={picked[i]} disabled={f.exists} />
              <span class="name">{f.session.name}</span>
              <span class="mono-sm target">{f.session.user ? `${f.session.user}@` : ""}{f.session.host}{f.session.port ? `:${f.session.port}` : ""}</span>
              {#if f.exists}<span class="mono-sm">{m.ssh_config_exists()}</span>{/if}
            </label>
          </li>
        {/each}
      </ul>
      <div class="actions">
        <span class="spacer"></span>
        <button id="btn-ssh-config-cancel" class="btn btn-secondary" type="button" onclick={() => sessions.addPicked([])}>{m.action_cancel()}</button>
        <button id="btn-ssh-config-add" class="btn btn-primary" type="submit" disabled={!count}>{m.ssh_config_add({ count })}</button>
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
  .dialog {
    width: 480px;
    max-height: 80vh;
    display: flex;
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
    min-height: 0;
    width: 100%;
  }
  h3 {
    margin: 0;
    font: var(--text-h3);
  }
  .hint {
    margin: 0;
    color: var(--text-secondary);
  }
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) 0;
  }
  .muted {
    color: var(--text-secondary);
  }
  .target {
    margin-left: auto;
    color: var(--text-secondary);
  }
  .actions {
    display: flex;
    gap: var(--space-2);
  }
  .spacer {
    flex: 1;
  }
</style>
