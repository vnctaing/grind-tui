# Run tests

On a problem page, `r` reloads the solution file from disk and runs the problem's embedded suite (`data/tests/<slug>.json`) in Node on a background thread, so the UI keeps drawing. The Status panel shows `running…`, then either `✓ N/N passed` or the first failing case: its inputs by parameter name, `expected` and `got`, a thrown error with its `<slug>.js:line`, a timeout, a load error, or a missing Node. When the run ends the Status panel is expanded, focused, and scrolled to the top.

## Sub-features

- `pass` a correct solution shows `Tests  ✓ N/N passed` and the hint `x to mark solved`. It does not mark the problem solved.
- `wrong` the first failing case shows `case K`, one `name = value` row per input, `expected`, `got`, and any `console.log` lines.
- `threw` an exception shows `case K threw <Error>: <message>` and the stack frames inside `<slug>.js`.
- `timeout` an infinite loop in a case shows `case K timed out after 2s`.
- `load-error` a syntax error or a renamed entry function shows `could not load <slug>.js` and the message.
- `node-missing` with no `node` on PATH, `Node.js not found on PATH. Install Node 20+ (nodejs.org) to run tests.`
- `no-suite` a problem without a suite shows `No tests for this problem yet.`
- `reload` the run uses the file on disk at the moment `r` is pressed, and the Code panel shows that same text.
- `run-on-save` saving the solution file from any editor reloads it (`Auto-synced from disk.`) and runs the suite with no key press. Saves that land during a run are read once that run ends and trigger exactly one more run. A problem with no suite only syncs and shows no error.

## How to get to it (user POV)

- Open a problem, edit `~/.grind-tui/<slug>.js` in any editor, press `r`. The help bar shows `r run tests`.

## Driving it with drive.py

Preconditions:

- `node` on PATH (`doctor.sh` checks). Seed `.grind-tui/two-sum.js` before `launch` so opening Two Sum keeps it.

- **Pass.** `key r`, `wait-for passed ~ 15`, `expect ✓ 17/17 passed`.
- **Wrong answer.** `write .grind-tui/two-sum.js` with a solution returning `[0, 0]`, `key r`, `wait-for ✗ ~ 15`, then `expect expected   [0,1]` and `expect got        [0,0]`.
- **Timeout.** Write `while (true) {}`, `key r`, `wait-for timed out after 2s ~ 15`.
- **Load error.** Write unbalanced braces, `key r`, `wait-for could not load two-sum.js ~ 15`.
- **Second suite.** `key b j Enter` opens Valid Parentheses, seeded with a correct solution; `key r` shows `✓`.
- **No suite.** Search `group anag`, `Esc`, `Enter` opens Group Anagrams, a NeetCode-only problem with no suite; `key r` shows `No tests for this problem yet.`
- **Run on save.** `scenarios/run-on-save.scn`: open Two Sum, then a `write .grind-tui/two-sum.js` step after `launch` (an external save) with a correct solution, `wait-for passed ~ 15` with no `r`; then write `return [0, 0]` and `wait-for ✗ ~ 15`, again with no `r`.
- **Node missing.** `scenarios/run-no-node.scn`: `no-node` before `launch`, then `key r`.

## Gotchas

- Every Grind 75 problem has a suite. NeetCode-only problems show the no-suite message.
- While a run result is showing and Status has focus, Status takes 60% of the column; `Tab` or `o` moves focus away and it shrinks back to 35%.
- At 80x24 the pass hint and the Node message wrap. Assert on their first words.
- Any `write` after `launch` now starts a run by itself, so in `run.scn` the following `key r` lands during that run and is ignored. Both scenarios still end on the written file's result.
- A timeout costs about 2 s per run, and the whole run is killed after 10 s.
