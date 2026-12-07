# Board session

Plain `grind` is the board. It claims the read side of `~/.grind-tui/session.json`, names the open problem there, and shows a banner under the top bar of the problem page that links it to `grind code` (the editor pane). Only one board runs at a time. A claim left by a process that is gone counts as free.

## Sub-features

- `single-board` a second `grind` while one is live prints `grind is already open in another pane.` to stderr and exits 1. It leaves the live claim alone.
- `stale-claim` a claim whose PID is dead (a board killed with `kill -9`) does not block a new board, and a dead editor shows no banner.
- `banner-none` with no live `grind code`, the banner reads `Run grind code in another pane to start coding · Y copy` (yellow, the command in cyan). `Y` copies `grind code`.
- `banner-writer` with a live `grind code`, the banner reads `✎ writing <slug> in <editor>` in mint. The board re-reads `session.json` on its idle tick (500 ms).
- `problem` opening a problem writes its slug to `session.json` `problem`; `b` sets it to `null`; quitting clears `read` and `problem`.
- `no-follow` a save to another problem's file opens nothing. Saves to the open problem's file still run its tests (see run-tests.md).
- `no-editor-keys` the board has no editor keys; `e` does nothing.
- `unknown-problem` `grind <slug>` with an unknown slug exits 2 before claiming.

## How to get to it (user POV)

- Pane 1: `grind`, open a problem. Pane 2: `grind code`.

## Driving it with drive.py

- **No editor.** `scenarios/read-banner.scn`: banner, help bar, `Y`, a save to `valid-parentheses.js` ignored, `session.json` after open, back and quit.
- **Live editor.** `scenarios/read-writer.scn`: `peer` starts a stand-in process, then `write .grind-tui/session.json` with `"pid": $PEER_PID` in `write` before `launch`. `wait-for ✎ writing two-sum in nvim`.
- **Second board.** `scenarios/read-refuse.scn`: the same `peer` trick in `read`, then `expect-exit 1`.
- **Stale claim.** `scenarios/read-stale.scn`: PID 99999999 in both sides.
- **Two real boards and kill -9.** `.audit/proof/u1/two-boards.sh` drives two real `grind` processes in tmux and records stderr and exit codes.

## Gotchas

- tmux keeps no output from a pane that exits at once, so the refusal text is proven by `cargo test` and `two-boards.sh`, not by a scenario.
- `freeze`'s font has no `✎` glyph, so PNGs show a box. The `.txt` has the real character.
- The JSON is pretty-printed, so assert on `"problem": "two-sum"` with the space.
