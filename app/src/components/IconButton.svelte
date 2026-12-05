<script lang="ts">
  // IconButton, 28 px, with an ActionTooltip: name, what it does, hotkey.
  import type { Snippet } from "svelte";

  let {
    label,
    hint = "",
    kbd = "",
    id = undefined,
    pressed = undefined,
    accent = false,
    tipAlign = "center",
    onclick,
    children,
  }: {
    label: string;
    hint?: string;
    kbd?: string;
    id?: string;
    pressed?: boolean;
    accent?: boolean;
    tipAlign?: "center" | "end" | "start";
    onclick: (e: MouseEvent) => void;
    children: Snippet;
  } = $props();
</script>

<span class="wrap">
  <button {id} class="icon-btn" class:accent class:pressed aria-label={label} aria-pressed={pressed} {onclick}>
    {@render children()}
  </button>
  <span class="tip {tipAlign}" role="tooltip">
    <span class="tip-title">{label}{#if kbd}<span class="tip-kbd mono-sm">{kbd}</span>{/if}</span>
    {#if hint}<span class="caption">{hint}</span>{/if}
  </span>
</span>

<style>
  .wrap {
    position: relative;
    display: inline-flex;
  }
  .icon-btn {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .icon-btn:hover {
    background: var(--bg-300);
    color: var(--text-primary);
  }
  .icon-btn.pressed {
    background: var(--accent-subtle);
    color: var(--accent);
  }
  .icon-btn.accent {
    background: var(--accent);
    color: var(--on-accent);
    box-shadow: var(--glow-accent);
  }
  .icon-btn.accent:hover {
    background: var(--accent-hover);
  }
  .tip {
    position: absolute;
    top: calc(100% + 6px);
    z-index: 50;
    display: none;
    flex-direction: column;
    gap: 2px;
    width: max-content;
    max-width: 260px;
    padding: var(--space-2) var(--space-3);
    background: var(--bg-200);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-popover);
    pointer-events: none;
  }
  .tip.center {
    left: 50%;
    transform: translateX(-50%);
  }
  .tip.end {
    right: 0;
  }
  .tip.start {
    left: 0;
  }
  .wrap:hover .tip,
  .icon-btn:focus-visible + .tip {
    display: flex;
  }
  .tip-title {
    font: var(--text-label);
    color: var(--text-primary);
    display: flex;
    gap: var(--space-3);
    justify-content: space-between;
  }
  .tip-kbd {
    color: var(--accent);
  }
</style>
