# Run tests

Opening a problem runs the problem's embedded suite (`data/tests/<slug>.json`) against the solution file in Node on a background thread, with no key press, so the UI keeps drawing. Each save re-runs it, and `r` re-runs it by hand. The Tests panel below the description shows `running…` on the first run, then either `✓ N/N passed` or the first failing case: its inputs by parameter name, `expected` and `got`, a thrown error with its `<slug>.js:line`, a timeout, a load error, or a missing Node. A re-run keeps the last result on screen at the same height and shows `running… N.Ns` at the start of the panel's right-hand hint until the new result lands. When the run ends the Tests panel is expanded and scrolled to the top. Focus stays where it was; only `r` focuses Tests. It is a few rows tall on a pass and about 60% of the body on a failure.

## Sub-features

- `open-runs` opening a problem with a suite shows its result with no key press.
- `pass` a correct solution shows `Tests  ✓ N/N passed`. It does not mark the problem solved.
- `wrong` the first failing case shows `case K`, one `name = value` row per input, `expected`, `got`, and any `console.log` lines.
- `threw` an exception shows `case K threw <Error>: <message>` and the stack frames inside `<slug>.js`.
- `timeout` an infinite loop in a case shows `case K timed out after 2s`.
- `load-error` a syntax error or a renamed entry function shows `could not load <slug>.js` and the message.
- `node-missing` with no `node` on PATH, `Node.js not found on PATH. Install Node 20+ (nodejs.org) to run tests.`
- `no-suite` a problem without a suite shows `No tests for this problem yet.` in the Tests panel as soon as it opens.
- `run-on-save` saving the solution file from any editor runs the suite with no key press. Saves that land during a run are read once that run ends and trigger exactly one more run. A problem with no suite runs nothing and shows no error.

## How to get to it (user POV)

- Open a problem; the result appears by itself. Edit and save `~/.grind-tui/<slug>.js` in any editor to re-run. The help bar shows `r run tests`.

## Driving it with drive.py

Preconditions:

- `node` on PATH (`doctor.sh` checks). Seed `.grind-tui/two-sum.js` before `launch` so opening Two Sum keeps it.

- **Pass on open.** `key Enter` on Two Sum seeded with a correct solution, then `wait-for ✓ 17/17 ~ 15` with no `r`.
- **Wrong answer.** `write .grind-tui/two-sum.js` with a solution returning `[0, 0]`, `key r`, `wait-for ✗ ~ 15`, then `expect expected   [0,1]` and `expect got        [0,0]`.
- **Timeout.** Write `while (true) {}`, `key r`, `wait-for timed out after 2s ~ 15`.
- **Load error.** Write unbalanced braces, `key r`, `wait-for could not load two-sum.js ~ 15`.
- **Second suite.** `key b j Enter` opens Valid Parentheses, seeded with a correct solution; it shows `✓` with no `r`.
- **No suite.** Search `group anag`, `Esc`, `Enter` opens Group Anagrams, a NeetCode-only problem with no suite; it shows `No tests for this problem yet.` on open, and again after `key r`.
- **Run on save.** `scenarios/run-on-save.scn`: open Two Sum and `wait-for Tests  ✗ 0/17 passed ~ 15` on the starter; then a `write .grind-tui/two-sum.js` step (an external save) with a correct solution, `wait-for ✓ 17/17 ~ 15` with no `r`; then write `return [0, 0]` and `wait-for ✗ ~ 15`, again with no `r`.
- **Re-run keeps the result.** Same scenario: write a solution that busy-waits 1.5 s at load, `wait-for running… ~ 5`, then `expect Tests  ✗ 0/17 passed` and `expect got        [0,0]` (the last result is still there), and `wait-for ─ watching ~/.grind-tui/two-sum.js ~ 15` for the run to end (while running, the hint reads `running… N.Ns · watching …`).
- **r focuses Tests.** In `run.scn`, after open `expect-ansi 48;2;255;42;109m Description`; after `key r`, `expect-ansi 48;2;255;42;109m Tests`.
- **Node missing.** `scenarios/run-no-node.scn`: `no-node` before `launch`, then `key Enter` and `wait-for Node.js not found ~ 10`.

## Gotchas

- Every Grind 75 problem has a suite. NeetCode-only problems show the no-suite message.
- A failing result takes about 60% of the body whatever has focus, also while it is re-running; a pass or the first `running…` keep the Tests panel to its content, at most half the body.
- A solution's module load has its own 2 s cap (`Timed out after 2s while loading`), so a slow-load fixture must stay under it.
- While `running…` ticks, the screen never settles, so use `wait-for` rather than `expect` around a run.
- At 80x24 the Node message wraps. Assert on its first words.
- The run on open lands right after `Enter`, so a `key r` straight after it is ignored while that run is going.
- Any `write` after `launch` now starts a run by itself, so in `run.scn` the following `key r` lands during that run and is ignored. Both scenarios still end on the written file's result.
- A timeout costs about 2 s per run, and the whole run is killed after 10 s.
