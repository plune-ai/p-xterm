<script lang="ts">
  // Panel switcher. Only «Sessions» exists so far; the other panels of the
  // design (agents, tunnels, commands, history) land with their epics.
  import { IconServer, IconSettings } from "../lib/icons";
  import { master } from "../lib/master.svelte";
  import { tabs } from "../lib/tabs.svelte";
  import { getLocale, locales, setLocale } from "../paraglide/runtime.js";
  import { m } from "../paraglide/messages.js";

  const LANGUAGE_NAMES: Record<string, string> = { en: "English", uk: "Українська" };
  let menuOpen = $state(false);

  function pick(locale: (typeof locales)[number]) {
    menuOpen = false;
    if (locale === getLocale()) return;
    // setLocale reloads the window, which ends every open terminal.
    if (tabs.list.length && !window.confirm(m.language_restart())) return;
    setLocale(locale);
  }
</script>

<nav class="rail" aria-label="Panels">
  <button class="rail-item active" aria-label={m.sessions_title()} aria-current="page" title={m.sessions_title()}>
    <IconServer size={16} />
  </button>
  <span class="spacer"></span>
  <div class="menu-anchor">
    <button class="rail-item" aria-label={m.settings()} aria-expanded={menuOpen} title={m.settings()} onclick={() => (menuOpen = !menuOpen)}>
      <IconSettings size={16} />
    </button>
    {#if menuOpen}
      <div class="menu" role="menu">
        <div class="overline menu-title">{m.language()}</div>
        {#each locales as l (l)}
          <button class="menu-item" role="menuitemradio" aria-checked={l === getLocale()} onclick={() => pick(l)}>
            {LANGUAGE_NAMES[l] ?? l}
          </button>
        {/each}
        <div class="overline menu-title">{m.master_section()}</div>
        {#if !master.enabled}
          <button id="menu-master-enable" class="menu-item" role="menuitem" onclick={() => ((menuOpen = false), master.ask("enable"))}>{m.master_menu_enable()}</button>
        {:else}
          {#if master.unlocked}
            <button id="menu-master-lock" class="menu-item" role="menuitem" onclick={() => ((menuOpen = false), master.lock())}>{m.master_menu_lock()}</button>
          {:else}
            <button id="menu-master-unlock" class="menu-item" role="menuitem" onclick={() => ((menuOpen = false), master.ask("unlock"))}>{m.master_menu_unlock()}</button>
          {/if}
          <button id="menu-master-disable" class="menu-item" role="menuitem" onclick={() => ((menuOpen = false), master.ask("disable"))}>{m.master_menu_disable()}</button>
        {/if}
      </div>
    {/if}
  </div>
</nav>

<style>
  .rail {
    grid-area: rail;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-2) 0;
    background: var(--bg-100);
    border-right: 1px solid var(--border);
  }
  .rail-item {
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .rail-item:hover {
    background: var(--bg-300);
    color: var(--text-primary);
  }
  .rail-item.active {
    background: var(--accent-subtle);
    border-color: var(--border-glow);
    color: var(--accent);
    box-shadow: var(--glow-accent);
  }
  .spacer {
    flex: 1;
  }
  .menu-anchor {
    position: relative;
  }
  .menu {
    position: absolute;
    left: calc(100% + 8px);
    bottom: 0;
    z-index: 60;
    width: 200px;
    padding: var(--space-1);
    background: var(--bg-200);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-popover);
  }
  .menu-title {
    padding: var(--space-1) var(--space-2);
  }
  .menu-item {
    display: block;
    width: 100%;
    height: 28px;
    padding: 0 var(--space-2);
    text-align: left;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    font: var(--text-body);
    cursor: pointer;
  }
  .menu-item:hover {
    background: var(--bg-300);
  }
  .menu-item[aria-checked="true"] {
    color: var(--accent);
  }
</style>
