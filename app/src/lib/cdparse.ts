// Pure parsing behind cwd.svelte.ts: resolves `cd` commands typed into a
// terminal against the known home/current directory. Kept free of Svelte
// runes so `npm test` can run it directly.

export interface DirInfo {
  home: string | null;
  cwd: string | null;
}

export function normalizePath(path: string): string {
  const out: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") out.pop();
    else out.push(part);
  }
  return "/" + out.join("/");
}

function unquote(s: string): string {
  if (s.length >= 2 && ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'")))) {
    return s.slice(1, -1);
  }
  return s;
}

/** Resolves a cd argument; null when the base is unknown (no home yet). */
export function resolveCd(base: string | null, home: string | null, rawArg: string): string | null {
  const arg = unquote(rawArg);
  if (arg === "" || arg === "~") return home;
  if (arg === "-") return base; // OLDPWD is not tracked; stay put
  if (arg.startsWith("/")) return normalizePath(arg);
  if (arg.startsWith("~/")) return home ? normalizePath(home + arg.slice(1)) : null;
  const from = base ?? home;
  return from ? normalizePath(`${from}/${arg}`) : null;
}

export class CdTracker {
  private info = new Map<string, DirInfo>();
  private buffers = new Map<string, string>();

  setHome(tabId: string, home: string) {
    const i = this.info.get(tabId) ?? { home: null, cwd: null };
    this.info.set(tabId, { ...i, home });
  }

  forget(tabId: string) {
    this.info.delete(tabId);
    this.buffers.delete(tabId);
  }

  of(tabId: string): DirInfo | undefined {
    return this.info.get(tabId);
  }

  /** Feed raw terminal input; returns the new DirInfo when cwd changed. */
  noteInput(tabId: string, data: string): DirInfo | undefined {
    const buf = (this.buffers.get(tabId) ?? "") + data;
    const lines = buf.split(/[\r\n]/);
    this.buffers.set(tabId, lines.pop() ?? "");
    let changed: DirInfo | undefined;
    for (let line of lines) {
      // Minimal line editing: backspace removes the character before it.
      while (/.\x7f|.\x08/.test(line)) line = line.replace(/.\x7f|.\x08/, "");
      line = line.replace(/[\x00-\x08\x0b-\x1f\x7f]/g, "");
      for (const segment of line.split(/&&|\|\||;/)) {
        const m = segment.trim().match(/^cd(?:\s+(.*))?$/);
        if (m) changed = this.applyCd(tabId, (m[1] ?? "").trim()) ?? changed;
      }
    }
    return changed;
  }

  private applyCd(tabId: string, arg: string): DirInfo | undefined {
    const i = this.info.get(tabId) ?? { home: null, cwd: null };
    const next = resolveCd(i.cwd ?? i.home, i.home, arg);
    if (!next || next === i.cwd) return undefined;
    const updated = { home: i.home, cwd: next };
    this.info.set(tabId, updated);
    return updated;
  }
}
