// Run with `npm test` (Node strips the types; no test framework needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { buildTree, filterSessions, pinned, recent } from "../src/lib/tree.ts";
import type { Session } from "../src/lib/ipc.ts";

function session(i: number, extra: Partial<Session> = {}): Session {
  return {
    id: `id-${i}`,
    name: `web-${i}`,
    folder: `Region-${i % 7}/Team-${i % 13}`,
    kind: "ssh",
    host: `10.0.${i % 250}.${i % 200}`,
    user: i % 2 ? "deploy" : "root",
    tags: [],
    pinned: false,
    created: 0,
    modified: 0,
    ...extra,
  };
}

test("folders nest and count their sessions", () => {
  const tree = buildTree([
    session(1, { folder: "Servers/Web", name: "b" }),
    session(2, { folder: "Servers/Web", name: "a" }),
    session(3, { folder: "Servers" }),
    session(4, { folder: "" }),
  ]);
  assert.equal(tree.count, 4);
  assert.equal(tree.sessions.length, 1);
  const servers = tree.folders[0];
  assert.equal(servers.path, "Servers");
  assert.equal(servers.count, 3);
  assert.deepEqual(servers.folders[0].sessions.map((s) => s.name), ["a", "b"]);
});

test("every word of the query must match, in any field, ignoring case", () => {
  const list = [
    session(1, { name: "db-primary", host: "192.0.2.10", folder: "Prod" }),
    session(2, { name: "db-replica", host: "192.0.2.11", folder: "Staging" }),
  ];
  assert.deepEqual(filterSessions(list, "DB prod").map((s) => s.id), ["id-1"]);
  assert.deepEqual(filterSessions(list, "192.0.2").length, 2);
  assert.equal(filterSessions(list, "  ").length, 2);
  assert.equal(filterSessions(list, "nothing").length, 0);
});

test("Recent is newest first and Pinned is by name", () => {
  const list = [
    session(1, { last_used: 10 }),
    session(2, { last_used: 30, pinned: true, name: "z" }),
    session(3, { pinned: true, name: "a" }),
    session(4, { last_used: 20 }),
  ];
  assert.deepEqual(recent(list).map((s) => s.id), ["id-2", "id-4", "id-1"]);
  assert.deepEqual(pinned(list).map((s) => s.name), ["a", "z"]);
});

// WBS 4.2.4.2: with 200+ sessions the filter answers within 50 ms.
test("filter and rebuild 500 sessions within 50 ms", () => {
  const list = Array.from({ length: 500 }, (_, i) => session(i));
  buildTree(filterSessions(list, "deploy")); // warm up
  const t0 = performance.now();
  for (const q of ["web-4", "deploy region-3", "10.0.1", "zzz"]) buildTree(filterSessions(list, q));
  const each = (performance.now() - t0) / 4;
  assert.ok(each < 50, `took ${each.toFixed(1)} ms per query`);
});
