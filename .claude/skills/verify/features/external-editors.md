# External editors

The problem page opens the solution file in an external editor from `~/.grind-tui/editors.json`. The editor keys sit in the help bar (`e nvim • v vim • C Cursor • V VSCode`). Blocking editors suspend the TUI; detached editors run in the background. Either way, a save re-runs the tests.

## Sub-features

- `ext-blocking` `e` nvim, `v` vim: TUI suspends, editor runs in the same terminal, `Back from vim.` on exit, and the save starts a run.
- `ext-detached` `C` Cursor, `V` VSCode: `Opened in Cursor.`, then each save starts a run.
- `ext-blocked` an untrusted command is refused: `Blocked: 'rm' is not a trusted editor`.

## How to get to it (user POV)

- Open a problem; the help bar lists the editor keys after the page keys (`r`, `Tab`, `p`, `o`, `b`, `q`, `x`).

## Driving it with drive.py

Preconditions:

- Seed `.grind-tui/editors.json` with vim (`v`), Cursor (`C`, detach), and an untrusted `rm` (`X`) before `launch`.

- **Keys.** `expect v vim` in the help bar. Editor keys come after `r`, `Tab`, `p`, `o`, `b`, `q`, `x`, so at 80 columns `C Cursor` no longer fits.
- **Blocked.** `key X`. The footer shows `Blocked: 'rm' is not a trusted editor` in place of the help bar.
- **Vim.** `key v`, `wait-for two-sum.js` (vim's own status line), `key G o`, `text // edited in vim`, `key Escape`, `text :wq`, `key Enter`. `wait-for Back from vim.`, then `wait-for ✗ 0/17 passed ~ 15`; the file contains the line and the screen does not (no code preview).
- **Cursor.** `key C`, `expect Opened in Cursor.`, `sleep 2`, `expect-file .grind-tui/two-sum.js ~ // saved by cursor stub`, `wait-for ✗ 0/17 passed ~ 15`, `expect-file launched.txt ~ cursor`.

## Gotchas

- `cursor` is installed on this machine. Outside `drive.py` the `C` key would open the real app.
- vim runs with an empty HOME, so no vimrc; its screen is plain and has no theme colours.
- The file watch polls `~/.grind-tui/*.js` every 500 ms on every page (see follow-and-edit.md).
- The Cursor stub's save gives the same `✗ 0/17` as before it, so the screen alone does not prove a second run; the file side effect does.
