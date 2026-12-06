// End-to-end smoke of the app window against tools/test-sshd (Windows: WebView2 over CDP).
//
//   bash tools/test-sshd/up.sh
//   cargo build -p pxterm-app
//   cd app && node e2e/smoke.mjs
//
// A scenario is named by the Plune case it checks (tests/plune/cases.md). The run writes
// e2e/results/junit.xml with one test per case, tagged `@P<case id>`, for `plune run import`.
// Exit 1 on any FAIL.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { chromium } from "playwright-core";

const ROOT = resolve(import.meta.dirname, "../..");
const EXE = join(ROOT, "target/debug/pxterm-app.exe");
const CDP_PORT = 9333;
const HOST = "127.0.0.1";
const PORT = 2222;
// The app runs with its own config folder, so the user's sessions and known_hosts stay untouched.
const CONFIG_DIR = join(tmpdir(), `pxterm-e2e-${process.pid}`);
const KNOWN_HOSTS = join(CONFIG_DIR, "known_hosts");
const FIXTURE = join(ROOT, "crates/pxterm-import/tests/fixtures/reference.mxtsessions");
const MREMOTENG = join(ROOT, "app/e2e/fixtures/confCons.xml");
const CSV = join(ROOT, "app/e2e/fixtures/sessions.csv");
const SSH_CONFIG = join(ROOT, "app/e2e/fixtures/ssh_config");

// xterm pads rows with no-break spaces; \s covers them.
const PROMPT = /\$\s*$/m;
const results = [];
let debugText = null;
// `title` is the Plune case title; `step` tells apart several scenarios of one case.
async function scenario(title, step, fn) {
  if (typeof step === "function") [step, fn] = ["", step];
  const started = Date.now();
  const name = step ? `${title} (${step})` : title;
  try {
    await fn();
    results.push({ ok: true, title, name, ms: Date.now() - started });
  } catch (e) {
    const message = e.message.split("\n")[0];
    results.push({ ok: false, title, name, ms: Date.now() - started, message });
    if (debugText) console.error(`--- ${name}: terminal ---\n${(await debugText().catch(() => "")).trimEnd()}`);
  }
}

// Case title (tags stripped) -> case id, from the document `plune pull` writes.
function caseIds() {
  const md = readFileSync(join(ROOT, "tests/plune/cases.md"), "utf8").replace(/\r\n/g, "\n");
  const ids = new Map();
  for (const m of md.matchAll(/<!-- test\n([\s\S]*?)-->\n## (.+)/g)) {
    const id = /^id: (\S+)/m.exec(m[1])?.[1];
    if (id) ids.set(m[2].replace(/\s@\S+/g, "").trim(), id);
  }
  return ids;
}

const xml = (s) => s.replace(/[<>&"]/g, (c) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;" })[c]);

function writeJunit() {
  const ids = caseIds();
  const byCase = new Map();
  for (const r of results) byCase.set(r.title, [...(byCase.get(r.title) ?? []), r]);
  const cases = [...byCase].map(([title, rs]) => {
    const id = ids.get(title);
    if (!id) console.error(`no Plune case titled "${title}" in tests/plune/cases.md: reported without a case id`);
    const failed = rs.filter((r) => !r.ok);
    const time = (rs.reduce((t, r) => t + r.ms, 0) / 1000).toFixed(3);
    const body = failed.length
      ? `<failure message="${xml(failed.map((r) => `${r.name}: ${r.message}`).join("; "))}"/>`
      : "";
    return `  <testcase classname="app.e2e.smoke" name="${xml(id ? `${title} @P${id}` : title)}" time="${time}">${body}</testcase>`;
  });
  const failures = cases.filter((c) => c.includes("<failure")).length;
  mkdirSync(join(ROOT, "app/e2e/results"), { recursive: true });
  writeFileSync(
    join(ROOT, "app/e2e/results/junit.xml"),
    `<?xml version="1.0" encoding="UTF-8"?>\n<testsuite name="pxterm-app-e2e" tests="${cases.length}" failures="${failures}">\n${cases.join("\n")}\n</testsuite>\n`,
  );
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitFor(fn, what, ms = 10000) {
  const end = Date.now() + ms;
  for (;;) {
    const v = await fn();
    if (v) return v;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await sleep(200);
  }
}

rmSync(CONFIG_DIR, { recursive: true, force: true }); // fresh: no sessions, no known hosts

const vite = spawn("npx", ["vite", "--port", "5173", "--strictPort"], { cwd: join(ROOT, "app"), shell: true });
const app = spawn(EXE, [], {
  env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${CDP_PORT}`, PXTERM_CONFIG_DIR: CONFIG_DIR, PXTERM_KEYCHAIN_SERVICE: "PXterm-e2e", PXTERM_SSH_CONFIG: SSH_CONFIG },
});

let browser;
try {
  browser = await waitFor(
    () => chromium.connectOverCDP(`http://127.0.0.1:${CDP_PORT}`).catch(() => null),
    "the app's CDP endpoint",
    60000,
  );
  const page = await waitFor(
    () => browser.contexts().flatMap((c) => c.pages()).find((p) => p.url().includes("5173")),
    "the app page",
    60000, // the first start after a frontend change waits for Vite to rebuild its deps
  );
  await page.waitForSelector("#btn-new-ssh");

  const dialogs = [];
  const promptAnswers = [];
  let acceptDialogs = true;
  page.on("dialog", async (d) => {
    dialogs.push(d.message());
    if (d.type() === "prompt") return d.accept(promptAnswers.shift() ?? "");
    await (acceptDialogs ? d.accept() : d.dismiss());
  });

  const activeText = () =>
    page.evaluate(() => {
      const c = [...document.querySelectorAll(".term-container")].find((e) => e.offsetParent !== null);
      return c ? c.querySelector(".xterm-rows")?.innerText ?? "" : "";
    });
  debugText = activeText;

  async function openSsh({ password, remember = false, agent = false }) {
    // The first click can land before main.js wires its handlers: retry until the dialog opens.
    await waitFor(async () => {
      await page.click("#btn-new-ssh");
      return page.isVisible("#ssh-host");
    }, "the SSH dialog");
    await page.fill("#ssh-host", HOST);
    await page.fill("#ssh-port", String(PORT));
    await page.fill("#ssh-username", "tester");
    await page.fill("#ssh-password", password);
    await page.setChecked("#ssh-remember", remember);
    await page.setChecked("#ssh-agent", agent);
    await page.click("#btn-ssh-connect");
  }
  async function forgetSaved() {
    await page.evaluate(() =>
      window.__TAURI_INTERNALS__.invoke("secret_forget", { username: "tester", host: "127.0.0.1", port: 2222 }),
    );
  }
  async function type(text) {
    await page.evaluate(() => {
      const c = [...document.querySelectorAll(".term-container")].find((e) => e.offsetParent !== null);
      c?.querySelector(".xterm-helper-textarea")?.focus();
    });
    await page.keyboard.type(text);
  }
  async function closeAllTabs() {
    for (const x of await page.$$(".tab-close")) await x.click();
    await waitFor(async () => (await page.$$(".tab")).length === 0, "all tabs closed");
  }

  await scenario("import a real MobaXterm.ini through the POC sidebar", "fixture lands in saved sessions", async () => {
    promptAnswers.push(FIXTURE, ""); // path, no master password; the keychain confirm is accepted
    await page.click("#btn-import");
    await waitFor(async () => /Imported \d+ session/.test(await page.textContent("#status-message")), "the import status");
    const status = await page.textContent("#status-message");
    if (!/Imported 5 session\(s\), 0 already there/.test(status)) throw new Error(`unexpected status: ${status}`);
    const tree = await page.textContent("#session-tree");
    for (const name of ["Reference SSH", "Reference SFTP", "Servers", "Web"]) {
      if (!tree.includes(name)) throw new Error(`"${name}" missing from the tree: ${tree}`);
    }
    const saved = JSON.parse(readFileSync(join(CONFIG_DIR, "sessions.json"), "utf8"));
    if (saved.sessions.length !== 5) throw new Error(`sessions.json holds ${saved.sessions.length} sessions`);
  });

  await scenario("import a real MobaXterm.ini through the POC sidebar", "second import adds nothing", async () => {
    promptAnswers.push(FIXTURE, "");
    await page.click("#btn-import");
    await waitFor(async () => /0 session\(s\), 5 already there/.test(await page.textContent("#status-message")), "the duplicate-free status");
  });

  await scenario("import a real MobaXterm.ini through the POC sidebar", "a saved session fills the SSH dialog", async () => {
    await page.click(".tree-session[title^='Reference SSH']");
    await waitFor(() => page.isVisible("#ssh-host"), "the SSH dialog");
    const host = await page.inputValue("#ssh-host");
    const user = await page.inputValue("#ssh-username");
    if (host !== "192.0.2.10" || user !== "testuser") throw new Error(`prefill ${user}@${host}`);
    await page.click("#btn-ssh-cancel");
    dialogs.length = 0; // the import prompts are not part of the trust scenarios below
  });

  // Session tree operations on the five imported fixture sessions.
  const row = (name) => `.tree-session[data-where="tree"][title^="${name} ("]`;
  const savedSessions = () => JSON.parse(readFileSync(join(CONFIG_DIR, "sessions.json"), "utf8")).sessions;
  const savedNames = () => savedSessions().map((s) => s.name);
  const menuItem = (label) => `.menu [role="menuitem"]:has-text("${label}")`;
  const center = (sel) =>
    page.$eval(sel, (e) => {
      const r = e.getBoundingClientRect();
      return { x: r.x + 40, y: r.y + r.height / 2 };
    });

  await scenario("rename a saved session in the tree", async () => {
    await page.click(row("Reference VNC"), { button: "right" });
    await page.click(menuItem("Rename"));
    await page.fill(".rename-input", "Lab VNC");
    await page.press(".rename-input", "Enter");
    await waitFor(async () => (await page.$(row("Lab VNC"))) !== null, "the renamed row");
    if (!savedNames().includes("Lab VNC")) throw new Error(`not saved: ${savedNames()}`);
  });

  await scenario("delete a saved session and undo it", async () => {
    await page.click(row("Lab VNC"), { button: "right" });
    await page.click(menuItem("Duplicate"));
    await waitFor(async () => (await page.$(row("Lab VNC (copy)"))) !== null, "the copy");
    await page.focus(row("Lab VNC (copy)"));
    await page.keyboard.press("Delete");
    await waitFor(async () => (await page.$(row("Lab VNC (copy)"))) === null, "the copy gone");
    if (savedNames().includes("Lab VNC (copy)")) throw new Error("deleted session is still in sessions.json");
    await page.click("#btn-undo");
    await waitFor(async () => (await page.$(row("Lab VNC (copy)"))) !== null, "the copy back after undo");
    if (!savedNames().includes("Lab VNC (copy)")) throw new Error("undo did not restore sessions.json");
  });

  await scenario("pin a session to the top of the tree", async () => {
    await page.click(row("Reference RDP"), { button: "right" });
    await page.click(menuItem("Pin"));
    await waitFor(
      async () => (await page.$('.tree-session[data-where="@pinned"][title^="Reference RDP ("]')) !== null,
      "Reference RDP under Pinned",
    );
  });

  await scenario("search filters the session tree", async () => {
    await page.click("#btn-search");
    await page.fill("#session-filter", "sftp");
    await waitFor(async () => (await page.$$('.tree-session[data-where="tree"]')).length === 1, "one match");
    if (!(await page.$(row("Reference SFTP")))) throw new Error("the SFTP session is not the match");
    await page.press("#session-filter", "Escape");
    await waitFor(async () => (await page.$$('.tree-session[data-where="tree"]')).length === 6, "the full tree back");
  });

  await scenario("drag a session into a folder", async () => {
    const from = await center(row("Lab VNC (copy)"));
    const to = await center('[data-drop="Servers/Web"]');
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x, from.y + 10, { steps: 3 });
    await page.mouse.move(to.x, to.y, { steps: 10 });
    await page.mouse.up();
    await waitFor(
      () => savedSessions().some((s) => s.name === "Lab VNC (copy)" && s.folder === "Servers/Web"),
      "the copy saved under Servers/Web",
    );
  });

  await scenario("first connection asks to trust the host key", async () => {
    await openSsh({ password: "tester-pass" });
    await waitFor(() => dialogs.length > 0, "the trust dialog");
    if (!/First connection/.test(dialogs[0]) || !/SHA256:/.test(dialogs[0]))
      throw new Error(`unexpected dialog: ${dialogs[0]}`);
    await waitFor(async () => PROMPT.test(await activeText()), "the remote prompt");
  });

  await scenario("connect with a password and run commands", async () => {
    await type("echo e2e-$((6*7))\r");
    await waitFor(async () => (await activeText()).includes("e2e-42"), "echo output");
  });

  await scenario("list and navigate directories", async () => {
    await page.fill("#sftp-path", "/");
    await page.click("#btn-sftp-list");
    await waitFor(async () => (await page.textContent("#sftp-tbody")).includes("etc"), "/etc in the SFTP listing");
  });

  await scenario("SFTP traffic never shows up in the terminal", async () => {
    for (const path of ["/", "/usr", "/"]) {
      await page.fill("#sftp-path", path);
      await page.click("#btn-sftp-list");
      await waitFor(async () => (await page.textContent("#sftp-tbody")).trim().length > 0, `listing of ${path}`);
    }
    await type("echo still-$((5*5))\r");
    await waitFor(async () => (await activeText()).includes("still-25"), "the terminal still answers");
    if (/openssh\.com|End of file/.test(await activeText())) throw new Error("SFTP protocol bytes in the terminal");
  });

  await scenario("the SFTP panel follows the terminal directory", async () => {
    await page.fill("#sftp-path", "/usr");
    await page.click("#btn-sftp-list");
    await waitFor(async () => (await page.textContent("#sftp-tbody")).includes("bin"), "listing of /usr");
    await type("cd /etc; echo fw1-$((6*6))\r");
    await waitFor(async () => (await activeText()).includes("fw1-36"), "the cd marker");
    if ((await page.inputValue("#sftp-path")) !== "/usr") throw new Error("the panel moved while follow was off");
    await page.click("#sftp-follow");
    await waitFor(async () => (await page.inputValue("#sftp-path")) === "/etc", "the panel at /etc after follow on");
    await waitFor(async () => (await page.textContent("#sftp-tbody")).includes("passwd"), "listing of /etc"); // the list settles before typing goes on
    await type("cd /var; echo fw2-$((6*6))\r");
    await waitFor(async () => (await activeText()).includes("fw2-36"), "the fw2 marker"); // the shell, not only the tracker
    await waitFor(async () => (await page.inputValue("#sftp-path")) === "/var", "the panel at /var after cd");
    await waitFor(async () => (await page.textContent("#sftp-tbody")).includes("log"), "listing of /var");
    await page.click("#sftp-follow");
    await type("cd /tmp; echo fw3-$((6*6))\r");
    await waitFor(async () => (await activeText()).includes("fw3-36"), "the cd /tmp marker");
    if ((await page.inputValue("#sftp-path")) !== "/var") throw new Error("the panel moved after follow off");
  });

  await scenario("file operations in the SFTP panel", async () => {
    await page.fill("#sftp-path", "/home/tester");
    await page.click("#btn-sftp-list");
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name=".ssh"]')) !== null, "the home listing");
    promptAnswers.push("e2e-dir");
    await page.click("#btn-sftp-mkdir");
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name="e2e-dir"]')) !== null, "the new folder");
    promptAnswers.push("e2e-renamed");
    await page.click('#sftp-tbody tr[data-name="e2e-dir"]', { button: "right" });
    await page.click(menuItem("Rename"));
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name="e2e-renamed"]')) !== null, "the renamed folder");
    promptAnswers.push("755");
    await page.click('#sftp-tbody tr[data-name="e2e-renamed"]', { button: "right" });
    await page.click(menuItem("Change permissions"));
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name="e2e-renamed"]')) !== null, "still listed after chmod");
    await page.click('#sftp-tbody tr[data-name="e2e-renamed"]', { button: "right" });
    await page.click(menuItem("Delete")); // the confirm dialog is accepted by the dialog handler
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name="e2e-renamed"]')) === null, "the folder deleted");
  });

  const DL_DIR = join(CONFIG_DIR, "dl");
  mkdirSync(DL_DIR, { recursive: true });

  await scenario("transfers queue with progress and a clean cancel", async () => {
    await type("dd if=/dev/zero of=/home/tester/big.bin bs=1M count=512; echo dd-$((8*8))\r");
    await waitFor(async () => (await activeText()).includes("dd-64"), "the test file created", 30000);
    await page.fill("#sftp-path", "/home/tester");
    await page.click("#btn-sftp-list");
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name="big.bin"]')) !== null, "big.bin in the listing");
    await page.click('#sftp-tbody tr[data-name="big.bin"]');
    const dests = [0, 1, 2, 3].map((i) => join(DL_DIR, `big-${i}.bin`));
    promptAnswers.push(...dests);
    for (let i = 0; i < 4; i++) await page.click("#btn-sftp-download");
    await waitFor(async () => (await page.$$("#sftp-transfers .transfer")).length === 4, "four transfers");
    await waitFor(async () => (await page.$$('#sftp-transfers .transfer[data-state="running"]')).length === 3, "three running at once");
    await waitFor(async () => (await page.$('#sftp-transfers .transfer[data-state="queued"]')) !== null, "one waiting in the queue");
    await waitFor(async () => (await page.$('#sftp-transfers .transfer[data-state="running"] .bar')) !== null, "a progress bar");
    // A queued transfer can be cancelled before it ever touches the disk.
    await page.click('#sftp-transfers .transfer[data-state="queued"] .t-cancel');
    await waitFor(async () => (await page.$$('#sftp-transfers .transfer[data-state="cancelled"]')).length === 1, "the queued one cancelled");
    const runningCancel = '#sftp-transfers .transfer[data-state="running"] .t-cancel';
    for (let tries = 0; tries < 10 && (await page.$(runningCancel)); tries++) {
      // A cancelled row re-renders at once; re-query instead of holding handles.
      await page.click(runningCancel).catch(() => {});
    }
    await waitFor(async () => (await page.$$('#sftp-transfers .transfer[data-state="cancelled"]')).length === 4, "all cancelled", 30000);
    for (const d of dests) if (existsSync(d)) throw new Error(`partial file left behind: ${d}`);
  });

  await scenario("a finished download lands whole on disk", async () => {
    await type("head -c 1048576 /dev/urandom > /home/tester/small.bin; echo sm-$((2*2))\r");
    await waitFor(async () => (await activeText()).includes("sm-4"), "the small file created");
    await page.fill("#sftp-path", "/home/tester");
    await page.click("#btn-sftp-list");
    await waitFor(async () => (await page.$('#sftp-tbody tr[data-name="small.bin"]')) !== null, "small.bin in the listing");
    await page.click('#sftp-tbody tr[data-name="small.bin"]');
    const dest = join(DL_DIR, "small.bin");
    promptAnswers.push(dest);
    await page.click("#btn-sftp-download");
    await waitFor(async () => (await page.$('#sftp-transfers .transfer[data-state="done"]')) !== null, "the download done", 30000);
    if (!existsSync(dest) || statSync(dest).size !== 1048576) throw new Error("the file is missing or truncated");
    await page.click("#btn-transfers-clear");
    await waitFor(async () => (await page.$$('#sftp-transfers .transfer[data-state="done"]')).length === 0, "finished transfers cleared");
    await type("rm -f /home/tester/big.bin /home/tester/small.bin\r");
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt after cleanup");
  });

  await scenario("remote exit closes the session", async () => {
    await type("exit\r");
    await waitFor(async () => (await activeText()).includes("[disconnected]"), "the disconnected marker");
    await closeAllTabs();
  });

  await scenario("first connection asks to trust the host key", "no dialog the second time", async () => {
    const before = dialogs.length;
    await openSsh({ password: "tester-pass" });
    await waitFor(async () => PROMPT.test(await activeText()), "the remote prompt");
    if (dialogs.length !== before) throw new Error(`a dialog appeared: ${dialogs.at(-1)}`);
    await closeAllTabs();
  });

  await scenario("wrong password shows a readable error", async () => {
    await openSsh({ password: "wrong" });
    await waitFor(async () => /authentication failed/i.test(await activeText()), "the auth error in the tab");
    await closeAllTabs();
  });

  await scenario("broadcast input goes to every open tab", async () => {
    await openSsh({ password: "tester-pass" });
    await waitFor(async () => PROMPT.test(await activeText()), "prompt in tab 1");
    await openSsh({ password: "tester-pass" });
    await waitFor(async () => (await page.$$(".tab")).length === 2 && PROMPT.test(await activeText()), "prompt in tab 2");
    await page.click("#btn-broadcast");
    await type("echo both-$((2+3))\r");
    // xterm pauses rendering of hidden tabs, so look at each tab the way a user would: open it.
    for (const [i, tabEl] of (await page.$$(".tab-label")).entries()) {
      await tabEl.click();
      await waitFor(async () => (await activeText()).includes("both-5"), `output in tab ${i + 1}`);
    }
    await page.click("#btn-broadcast");
    await closeAllTabs();
  });

  await scenario("connection drop reconnects and keeps the scrollback", async () => {
    await openSsh({ password: "tester-pass" });
    await waitFor(async () => PROMPT.test(await activeText()), "the remote prompt");
    await type("echo before-$((3*3))\r");
    await waitFor(async () => (await activeText()).includes("before-9"), "output before the drop");
    const r = spawnSync("docker", ["restart", "-t", "0", "pxterm-test-sshd"]);
    if (r.status !== 0) throw new Error(`docker restart failed: ${r.stderr}`);
    await waitFor(async () => (await activeText()).includes("[reconnected]"), "the reconnect", 20000);
    if (!(await activeText()).includes("before-9")) throw new Error("the scrollback was lost");
    await type("echo after-$((4*4))\r");
    await waitFor(async () => (await activeText()).includes("after-16"), "output after the reconnect");
    await closeAllTabs();
  });

  await scenario("remembered password connects without typing it", async () => {
    await forgetSaved();
    await openSsh({ password: "tester-pass", remember: true });
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt with the typed password");
    await closeAllTabs();
    await openSsh({ password: "" });
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt with the saved password");
    await closeAllTabs();
  });

  await scenario("remembered password connects without typing it", "forget removes it", async () => {
    await forgetSaved();
    await openSsh({ password: "" });
    await waitFor(async () => /enter a password/.test(await activeText()), "the request for a password");
    await closeAllTabs();
  });

  await scenario("SSH agent login", "no agent running gives a readable error", async () => {
    await openSsh({ password: "", agent: true });
    await waitFor(async () => /SSH agent: no SSH agent is running/.test(await activeText()), "the agent error", 25000);
    await closeAllTabs();
  });

  // Other importers (WBS 4.2.3): one path prompt, no master password or keychain question.
  // The status line still shows the previous import: wait for the file to be rewritten too.
  async function importPath(path, expected = /Imported \d+ session/) {
    const before = dialogs.length;
    const mtime = statSync(join(CONFIG_DIR, "sessions.json")).mtimeMs;
    promptAnswers.push(path);
    await page.click("#btn-import");
    await waitFor(
      async () =>
        statSync(join(CONFIG_DIR, "sessions.json")).mtimeMs !== mtime &&
        expected.test(await page.textContent("#status-message")),
      `status ${expected}`,
    );
    if (dialogs.length - before !== 1) throw new Error(`expected only the path prompt, got ${dialogs.slice(before)}`);
  }
  const savedBrief = (name) => {
    const s = savedSessions().find((x) => x.name === name);
    return s && `${s.folder}|${s.kind}|${s.user ?? ""}@${s.host}:${s.port}`;
  };

  await scenario("import an mRemoteNG confCons.xml through the sidebar", async () => {
    await importPath(MREMOTENG, /Imported 2 session\(s\), 0 already there/);
    if (savedBrief("mR web-1") !== "mR Prod/mR Web|ssh|deploy@192.0.2.10:22") throw new Error(savedBrief("mR web-1"));
    if (savedBrief("mR dc") !== "mR Prod|rdp|admin@192.0.2.20:3389") throw new Error(savedBrief("mR dc"));
    const tree = await page.textContent("#session-tree");
    for (const name of ["mR Prod", "mR Web", "mR web-1"]) if (!tree.includes(name)) throw new Error(`"${name}" missing from the tree`);
    await importPath(MREMOTENG, /Imported 0 session\(s\), 2 already there/);
  });

  await scenario("import a CSV sessions file through the sidebar", async () => {
    await importPath(CSV, /Imported 2 session\(s\), 0 already there/);
    if (savedBrief("csv-db") !== "CSV Imports|ssh|postgres@192.0.2.30:22") throw new Error(savedBrief("csv-db"));
    if (savedBrief("csv-cache") !== "CSV Imports|ssh|@192.0.2.31:6022") throw new Error(savedBrief("csv-cache"));
  });

  await scenario("import hosts from ~/.ssh/config with suggestions", async () => {
    const hosts = async () => page.$$eval("#ssh-config-dialog input[data-host]", (els) => els.map((e) => `${e.dataset.host}:${e.checked ? "on" : "off"}:${e.disabled ? "saved" : "new"}`));
    promptAnswers.push("ssh");
    await page.click("#btn-import");
    await page.waitForSelector("#ssh-config-dialog");
    const first = (await hosts()).join(" ");
    if (first !== "cfg-web:on:new cfg-bastion:on:new") throw new Error(`suggestions: ${first}`);
    await page.click('#ssh-config-dialog input[data-host="cfg-bastion"]');
    await page.click("#btn-ssh-config-add");
    await waitFor(async () => /Imported 1 session\(s\), 0 already there/.test(await page.textContent("#status-message")), "the import status");
    if (savedBrief("cfg-web") !== "SSH config|ssh|deploy@192.0.2.40:2201") throw new Error(savedBrief("cfg-web"));
    if (savedBrief("cfg-bastion")) throw new Error("an unticked host was added");
    promptAnswers.push("ssh");
    await page.click("#btn-import");
    await page.waitForSelector("#ssh-config-dialog");
    const again = (await hosts()).join(" ");
    if (again !== "cfg-web:off:saved cfg-bastion:on:new") throw new Error(`second time: ${again}`);
    await page.click("#btn-ssh-config-cancel");
    await waitFor(async () => !(await page.$("#ssh-config-dialog")), "the dialog closed");
  });

  await scenario("import PuTTY sessions from the Windows registry", "the command answers without asking for a file", async () => {
    // The runner may have no PuTTY: the count is not checked here, the registry read is (cargo test).
    await importPath("putty");
  });

  // Master password (WBS 4.2.2.2-3). Secrets go to the "PXterm-e2e" keychain service, never the user's own.
  async function masterMenu(id) {
    await page.click('button[aria-label="Settings"]');
    await page.click(`#${id}`);
    await page.waitForSelector("#master-dialog");
  }
  async function masterSubmit(password, confirm) {
    await page.fill("#master-password", password);
    if (confirm !== undefined) await page.fill("#master-confirm", confirm);
    await page.click("#btn-master-ok");
  }
  // A real WM_WTSSESSION_CHANGE (lock = 7, unlock = 8) posted to the app window.
  function osSession(code) {
    const ps = `Add-Type -Name U -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);';
      $h = (Get-Process -Id ${app.pid}).MainWindowHandle; if ($h -eq 0) { exit 2 }
      if (-not [W.U]::PostMessage($h, 0x2B1, [System.IntPtr]${code}, [System.IntPtr]0)) { exit 3 }`;
    const r = spawnSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" });
    if (r.status !== 0) throw new Error(`PostMessage failed (${r.status}): ${r.stderr}`);
  }

  await scenario("master password protects saved passwords", "turning it on encrypts the saved password", async () => {
    await forgetSaved();
    await openSsh({ password: "tester-pass", remember: true });
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt with the typed password");
    await closeAllTabs();
    await masterMenu("menu-master-enable");
    await masterSubmit("weakpass", "weakpass");
    await waitFor(async () => /3 of: lower case/.test((await page.textContent("#master-error")) ?? ""), "the policy error");
    await masterSubmit("E2e-Master-77", "E2e-Master-77");
    await waitFor(async () => /Master password on; [1-9]\d* saved secret/.test(await page.textContent("#status-message")), "the enabled status");
  });

  await scenario("master password protects saved passwords", "locked: the saved password needs it, a wrong one is refused", async () => {
    await page.click('button[aria-label="Settings"]');
    await page.click("#menu-master-lock");
    await openSsh({ password: "" });
    await page.waitForSelector("#master-dialog");
    await masterSubmit("E2e-Master-78");
    await waitFor(async () => /wrong master password/.test((await page.textContent("#master-error")) ?? ""), "the wrong-password error");
    await masterSubmit("E2e-Master-77");
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt with the unsealed saved password");
    await closeAllTabs();
  });

  await scenario("master password protects saved passwords", "locking the computer locks PXterm and asks again on unlock", async () => {
    osSession(7);
    await waitFor(async () => /Locked: saved passwords/.test(await page.textContent("#status-message")), "the locked status");
    osSession(8);
    await page.waitForSelector("#master-dialog");
    await masterSubmit("E2e-Master-77");
    await waitFor(async () => !(await page.$("#master-dialog")), "the dialog closed");
    await openSsh({ password: "" });
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt without a dialog");
    if (await page.$("#master-dialog")) throw new Error("asked for the master password while unlocked");
    await closeAllTabs();
  });

  await scenario("master password protects saved passwords", "turning it off keeps the saved password usable", async () => {
    await masterMenu("menu-master-disable");
    await masterSubmit("E2e-Master-77");
    await waitFor(async () => /Master password off; [1-9]\d* saved secret/.test(await page.textContent("#status-message")), "the disabled status");
    await page.click('button[aria-label="Settings"]');
    if (!(await page.$("#menu-master-enable")) || (await page.$("#menu-master-lock"))) throw new Error("the menu still offers Lock");
    await page.click('button[aria-label="Settings"]'); // close the menu
    await openSsh({ password: "" });
    await waitFor(async () => PROMPT.test(await activeText()), "the prompt with the plain saved password");
    await closeAllTabs();
    await forgetSaved();
  });

  acceptDialogs = false;
  await scenario("declining the trust dialog does not connect", async () => {
    rmSync(KNOWN_HOSTS, { force: true });
    const before = dialogs.length;
    await openSsh({ password: "tester-pass" });
    await waitFor(() => dialogs.length > before, "the trust dialog");
    await waitFor(async () => /Connection failed/.test(await activeText()), "the refusal in the tab");
    await closeAllTabs();
  });
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  spawn("taskkill", ["/pid", String(vite.pid), "/T", "/F"], { shell: true });
}

for (const r of results) console.log(`${r.ok ? "PASS" : "FAIL"}  ${r.name}${r.ok ? "" : `  ${r.message}`}`);
writeJunit();
process.exit(results.some((r) => !r.ok) || results.length === 0 ? 1 : 0);
