// Pure logic of the sessions sidebar: folder tree, search filter, Recent and
// Pinned. No Svelte here, so app/tests can run it under plain Node.
import type { Session } from "./ipc";

export interface Folder {
  name: string;
  path: string;
  folders: Folder[];
  sessions: Session[];
  count: number;
}

export function buildTree(list: Session[]): Folder {
  const root: Folder = { name: "", path: "", folders: [], sessions: [], count: 0 };
  const byPath = new Map<string, Folder>([["", root]]);
  for (const s of list) {
    let node = root;
    node.count++;
    for (const part of s.folder.split("/").filter(Boolean)) {
      const path = node.path ? `${node.path}/${part}` : part;
      let next = byPath.get(path);
      if (!next) {
        next = { name: part, path, folders: [], sessions: [], count: 0 };
        byPath.set(path, next);
        node.folders.push(next);
      }
      node = next;
      node.count++;
    }
    node.sessions.push(s);
  }
  for (const f of byPath.values()) {
    f.folders.sort((a, b) => a.name.localeCompare(b.name));
    f.sessions.sort((a, b) => a.name.localeCompare(b.name));
  }
  return root;
}

/** Every word of the query must appear in the name, host, user or folder. */
export function filterSessions(list: Session[], query: string): Session[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return list;
  return list.filter((s) => {
    const hay = `${s.name} ${s.host ?? ""} ${s.user ?? ""} ${s.folder}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

export function recent(list: Session[], limit = 5): Session[] {
  return list
    .filter((s) => s.last_used)
    .sort((a, b) => b.last_used! - a.last_used!)
    .slice(0, limit);
}

export function pinned(list: Session[]): Session[] {
  return list.filter((s) => s.pinned).sort((a, b) => a.name.localeCompare(b.name));
}

