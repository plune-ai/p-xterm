# Desktop UI

The app in `app/` follows the PXterm design in Figma (pages Foundations, Components and Main).

## Stack

- Tauri 2 + Svelte 5 + TypeScript, built with Vite. Chosen on 05.12.2026 over React and plain JS: the window holds many stateful widgets (tree, tabs, menus, dialogs) while the terminal must stay untouched by re-renders.
- Every terminal is an xterm.js instance created once per tab in `src/lib/tabs.svelte.ts`. Components only move its DOM element into place, and SSH output goes from the Tauri event straight to `term.write`.
- Checks: `npm run check` (types and accessibility), `npm run build`, and the e2e suite `app/e2e/smoke.mjs` against `tools/test-sshd`.

## Design system

- Tokens: `src/design/tokens.css`, copied from the design system (`tokens.json`), dark and light themes. Components use the tokens only, never raw colours.
- Fonts: IBM Plex Sans and JetBrains Mono from `@fontsource-variable` (OFL-1.1).
- Icons: Lucide from `@lucide/svelte` (ISC), imported one by one in `src/lib/icons.ts`. Use the design set of 40 icons; an icon outside it needs the designer's agreement first.
- States are never colour alone: an icon or a word goes with every status colour.

## Languages

- Paraglide JS compiles `messages/<locale>.json` into typed functions (`m.key()`), so a missing key fails the build.
- English is the base locale; Ukrainian ships too. The locale comes from the user's choice (Settings, rail) or falls back to English; the OS language is not guessed.
- Switching the language reloads the window, which closes open terminals, so the app asks first.
- Every user-visible string goes through `m.*`. Technical names (SSH, SFTP, host, port) are not translated.

## Sessions sidebar

- Tree logic (folders, search, Recent, Pinned) lives in `src/lib/tree.ts` without Svelte, with tests in `app/tests` (`npm test`). Filtering and rebuilding 500 sessions stays under 50 ms.
- Rows: click opens the connect dialog; right-click, Shift+F10 or the context-menu key opens the menu (Connect, Rename F2, Duplicate, Pin, Delete Del). A delete can be undone for 10 s.
- Dragging a row onto a folder header moves it; the zone at the bottom moves it to the top level. Dragging uses pointer events, not HTML5 drag and drop: on Windows HTML5 drag and drop needs the window's native file drop turned off (`dragDropEnabled: false`), and the SFTP panel will need native file drop for uploads.
