<script lang="ts">
  // Main window, as on the Figma page «001-Pages-Main»: top bar, rail,
  // sessions sidebar, tabs with the terminal, a right dock, status bar.
  import Rail from "./components/Rail.svelte";
  import MasterDialog from "./components/MasterDialog.svelte";
  import SshConfigDialog from "./components/SshConfigDialog.svelte";
  import SessionsPanel from "./components/SessionsPanel.svelte";
  import SftpPanel from "./components/SftpPanel.svelte";
  import SshDialog from "./components/SshDialog.svelte";
  import StatusBar from "./components/StatusBar.svelte";
  import TopBar from "./components/TopBar.svelte";
  import Workspace from "./components/Workspace.svelte";
  import { listen } from "@tauri-apps/api/event";
  import { ipc, type Session } from "./lib/ipc";
  import { master } from "./lib/master.svelte";
  import { sessions } from "./lib/sessions.svelte";
  import { setStatus } from "./lib/status.svelte";
  import { tabs, type ConnectRequest } from "./lib/tabs.svelte";
  import { getLocale } from "./paraglide/runtime.js";
  import { m } from "./paraglide/messages.js";

  document.documentElement.lang = getLocale();

  let sftpOpen = $state(true);
  // null: closed; {session: null}: a new session; {session}: from a saved one.
  let dialog = $state<{ session: Session | null } | null>(null);

  function openSaved(s: Session) {
    if (s.kind !== "ssh" && s.kind !== "sftp") return setStatus(m.session_cannot_open({ name: s.name, kind: s.kind }));
    dialog = { session: s };
  }

  async function connect(req: ConnectRequest, savedId: string | null) {
    dialog = null;
    const tab = await tabs.connect(req);
    if (savedId && tab.connected) ipc.sessionTouch(savedId).then(() => sessions.load(), () => {});
  }

  sessions.load();
  master.load();
  // The OS session was locked (key dropped) or unlocked (ask for it again), WBS 4.2.2.3.
  listen("master-locked", () => {
    master.load();
    setStatus(m.master_locked_status());
  });
  listen("master-unlock-needed", () => master.load().then(() => master.enabled && !master.unlocked && master.ask("unlock")));
</script>

<div class="window" class:dock={sftpOpen}>
  <TopBar onNewSsh={() => (dialog = { session: null })} bind:sftpOpen />
  <Rail />
  <SessionsPanel onOpen={openSaved} />
  <Workspace />
  {#if sftpOpen}<SftpPanel />{/if}
  <StatusBar />
</div>

{#if sessions.suggestions}
  <SshConfigDialog found={sessions.suggestions} />
{/if}

{#if master.dialog}
  <MasterDialog mode={master.dialog.mode} done={master.dialog.done} />
{/if}

{#if dialog}
  <SshDialog prefill={dialog.session} onConnect={connect} onClose={() => (dialog = null)} />
{/if}

<style>
  .window {
    display: grid;
    height: 100%;
    grid-template-columns: 52px 256px minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr) auto;
    grid-template-areas:
      "top top top"
      "rail side center"
      "status status status";
  }
  .window.dock {
    grid-template-columns: 52px 256px minmax(0, 1fr) 340px;
    grid-template-areas:
      "top top top top"
      "rail side center dock"
      "status status status status";
  }
</style>
