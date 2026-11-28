# Follow mode and grind edit

grind runs in one pane like `jest --watch`; the user edits in any other pane or app. Saving any `~/.grind-tui/<slug>.js` makes grind open that problem and run its tests. `grind edit <problem>` opens the right file in `$VISUAL`/`$EDITOR` in the current terminal, and the problem page names that command.

## Sub-features

- `follow` a save to another problem's file switches the TUI to it (from the list or another problem) and runs it. A save to a file whose name is not a catalog slug switches nothing. While a search is being typed, the switch waits until the search closes.
- `grind-edit` `grind edit <problem>` takes a slug, `two sum` style words, or a unique part of a slug or title. It seeds the starter if the file is missing (saved work is never replaced), then execs `--editor`, `$VISUAL`, `$EDITOR`, the first non-detached editor in `editors.json`, or nvim. It exits with the editor's status. Ambiguous or unknown queries print to stderr and exit 2; an editor that cannot start exits 127.

## How to get to it (user POV)

- Pane 1: `grind`. Pane 2: `grind edit two-sum`, edit, save. Pane 1 follows.
- On a problem page the top bar ends with `edit: grind edit <slug>`; `Y` copies `grind edit <slug>`.

## Driving it with drive.py

- **Follow.** `scenarios/follow.scn`: `write .grind-tui/valid-parentheses.js` after `launch` is the external save; `wait-for valid-parentheses.js` (Tests title) and `wait-for ✓`.
- **grind edit.** `scenarios/grind-edit.scn` and `grind-edit-ambiguous.scn`: `env EDITOR=edit-stub`, `launch edit two sum`, `expect-exit`, then `expect-file launched.txt`.

## Gotchas

- tmux keeps no output from a pane that exits at once, so the ambiguous candidate list is proven by `cargo test` and `.audit/proof/grind-edit-cli.txt`, not by a scenario.
- The list page wording `Valid Parentheses` is also a list row; assert on `valid-parentheses.js` to prove the problem page.
