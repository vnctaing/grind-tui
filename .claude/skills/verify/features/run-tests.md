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
- **No suite.** From the list, the 11th row (Lowest Common Ancestor of a Binary Search Tree) has no suite; `key r` shows `No tests for this problem yet.`
- **Node missing.** `scenarios/run-no-node.scn`: `no-node` before `launch`, then `key r`.

## Gotchas

- The first 10 Grind 75 problems have suites, plus `reverse-linked-list`, `min-stack` and `lowest-common-ancestor-of-a-binary-tree`. Every other problem shows the no-suite message.
- While a run result is showing and Status has focus, Status takes 60% of the column; `Tab` or `o` moves focus away and it shrinks back to 35%.
- At 80x24 the pass hint and the Node message wrap. Assert on their first words.
- A timeout costs about 2 s per run, and the whole run is killed after 10 s.
