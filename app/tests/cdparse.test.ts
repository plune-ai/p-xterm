// Run with `npm test` (Node strips the types; no test framework needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { CdTracker, normalizePath, resolveCd } from "../src/lib/cdparse.ts";

test("normalizePath resolves dot segments and keeps the path absolute", () => {
  assert.equal(normalizePath("/var/log/../tmp/./x"), "/var/tmp/x");
  assert.equal(normalizePath("/.."), "/");
  assert.equal(normalizePath("a/b"), "/a/b");
});

test("resolveCd: absolute, relative, home, tilde and quoted", () => {
  assert.equal(resolveCd("/var", "/home/tester", "/etc"), "/etc");
  assert.equal(resolveCd("/var", "/home/tester", "log"), "/var/log");
  assert.equal(resolveCd("/var/log", "/home/tester", ".."), "/var");
  assert.equal(resolveCd("/var", "/home/tester", ""), "/home/tester");
  assert.equal(resolveCd("/var", "/home/tester", "~"), "/home/tester");
  assert.equal(resolveCd("/var", "/home/tester", "~/files"), "/home/tester/files");
  assert.equal(resolveCd("/var", "/home/tester", '"my dir"'), "/var/my dir");
  assert.equal(resolveCd(null, null, "relative"), null); // no base yet
  assert.equal(resolveCd("/var", "/home/tester", "-"), "/var"); // OLDPWD untracked: stay
});

test("tracker follows a typed cd after home is known", () => {
  const t = new CdTracker();
  t.setHome("tab-1", "/home/tester");
  t.noteInput("tab-1", "cd /var/log\r");
  assert.equal(t.of("tab-1")?.cwd, "/var/log");
  t.noteInput("tab-1", "cd ..\r");
  assert.equal(t.of("tab-1")?.cwd, "/var");
});

test("tracker handles compound commands and segmented input", () => {
  const t = new CdTracker();
  t.setHome("tab-1", "/home/tester");
  t.noteInput("tab-1", "cd /etc && ls -la\r");
  assert.equal(t.of("tab-1")?.cwd, "/etc");
  t.noteInput("tab-1", "cd /va"); // still being typed: no newline yet
  assert.equal(t.of("tab-1")?.cwd, "/etc");
  t.noteInput("tab-1", "r/log\r");
  assert.equal(t.of("tab-1")?.cwd, "/var/log");
});

test("tracker applies backspace before resolving", () => {
  const t = new CdTracker();
  t.setHome("tab-1", "/home/tester");
  t.noteInput("tab-1", "cd /tmpq\x7f\r"); // typed /tmpq, erased q
  assert.equal(t.of("tab-1")?.cwd, "/tmp");
});

test("a cd before home resolves absolute paths only", () => {
  const t = new CdTracker();
  t.noteInput("tab-1", "cd /var/log\r");
  assert.equal(t.of("tab-1")?.cwd, "/var/log");
  const t2 = new CdTracker();
  t2.noteInput("tab-2", "cd subdir\r");
  assert.equal(t2.of("tab-2")?.cwd ?? null, null);
});
