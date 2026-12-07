T2 (two linked processes, a new shared session contract, removes follow mode and `grind edit`): rethink the edit loop as `grind` + `grind code`.

# grind / grind code sessions plan

Base: branch `follow-mode` 03aa76c. New branch `read-write`, worktree `.claude/worktrees/read-write`.

## Requirements
| ID | requirement | source | proof |
|---|---|---|---|
| R1 | `grind` shall run the TUI. A second `grind` shall refuse with "already open in another pane" while one is running. | "grind read" and "grind write" … "You can only open one session at once for now." / "Refuse" | tmux transcript: second read refuses, exit code |
| R2 | `grind code` shall run the user's editor on the problem open in `grind`. A second `grind code` shall refuse. | "grind write" … "They are linked somehow." / "1) a)" / "Refuse" | tmux: write opens read's problem; second write refuses |
| R3 | While no write session is open, `grind` shall show a banner telling the user to run `grind code` in another pane (`Y` copies it); once one is open it shall show which editor is writing which problem. | "If grind read is open and not grind write, it should indicate the user that a write session should be open somehow." | screenshots before/after starting write |
| R4 | Opening another problem in `grind` shall move the write session to it: in place for nvim, VS Code, Cursor, Zed, Sublime and emacsclient; for any other editor, `grind` shall say "quit <editor> to switch", and `grind code` shall reopen on the new problem when the editor exits. | "1) a)", "would it work for any text editor ?", "Okay" | tmux: real nvim swaps buffer; stub editor reopens after quit |
| R5 | Saving the write session's file shall run its tests in `grind`, as today. | derived from R2 (keeps the existing save-runs-tests loop) | tmux: save → ✓/✗ in read |
| R6 | When `grind code` starts with no `grind` running, it shall wait and say "Waiting for grind…"; when read is on the list, write shall say "Pick a problem in grind". | derived from R2, R3 (onboarding) | tmux transcript |
| R8 | On the board (list or problem page), typing digits shall open a "go to #" prompt; Enter shall open the problem with that LeetCode number (e.g. 1 → Two Sum); Esc cancels; a number not in grind's lists shows "No problem #N in grind". | "I also want to add a feature where i can just type the number of the LC to go to that problem for example two sums is number 1" | unit tests + tmux screenshots of the prompt and of #1 opening |
| R9 | The binary shall embed an index of every LeetCode problem (number, slug, title, difficulty, premium), generated once by a script from LeetCode's public problem list. Going to a number outside grind's 167 problems shall open a small page: title, difficulty, a "not in Grind 75 / NeetCode 150" note and the LeetCode link (`o` opens it), with no tests. | "Not just the 167, all the leetcode questions" / "do a)" | script transcript, index size, tmux screenshot of #42 page |
| R7 | A session left by a crashed process shall not block a new one (dead PID = free). | derived from R1, R2 | test: kill -9 read, start read again |

## Out of scope
- More than one read or write at a time; several machines.
- Write choosing the problem (`grind write two-sum`).
- Detecting or driving the terminal multiplexer (herdr, tmux).
- Swapping files in place for vim, helix, nano, micro.

## Interfaces (frozen at G1)
- `src/session.rs` owns `~/.grind-tui/session.json`:
  `Session { read: Option<Peer>, write: Option<WritePeer>, problem: Option<String /*slug*/> }`,
  `Peer { pid: u32 }`, `WritePeer { pid: u32, editor: String, swap: Swap }`,
  `enum Swap { Nvim { socket: PathBuf }, Cli { program: String /*code -r, cursor -r, zed, subl, emacsclient -n*/ }, Restart }`.
  Functions: `claim_read() -> Result<Guard, Busy>`, `claim_write(editor) -> Result<Guard, Busy>`, `load() -> Session`, `set_problem(Option<&str>)`. `Guard` drops its claim on exit. A claim whose PID is dead counts as free. Writes go to a temp file then rename.
- Read writes `problem`; write only reads it. Both poll `session.json` on the existing 250 ms tick.
- nvim is started by write with `--listen ~/.grind-tui/nvim.sock`; swap = `nvim --server <sock> --remote <file>`.

## Units
- U1 `session-opus` (R1, R3, R6 read side, R7): `src/session.rs`, `src/main.rs` (plain `grind` claims the read side; no `read` subcommand), `src/tui/app.rs`, `src/tui/problem_view.rs` banner, scenarios `read-*.scn`. Exit: unit tests for claims + stale PID, tmux screenshots of banner with and without a write peer (stub write via a hand-written session.json).
- U2 `write-opus` (R2, R4, R5, R6 write side): `src/code.rs`, `src/main.rs` `code` subcommand, scenarios `write-*.scn`. Entry: U1 merged. Exit: tmux two-pane transcript with real nvim swapping, stub editor quit-to-switch, save → result in read.
- U3 `goto-opus` (R8, R9): also `scripts/gen_index.py`, `data/index.json`, `src/catalog/` (index type + lookup), small page rendering. `src/tui/app.rs` key handling, `src/tui/list_view.rs`/`problem_view.rs` prompt rendering, scenario `goto-*.scn`. Entry: U1 merged (same files). Runs in parallel with U2 (disjoint files). Catalog ids are LeetCode numbers (unique, 1..2013), so no data change.
- Each unit: fresh reviewer re-runs its scenario (G2). Chief runs the two-pane end-to-end at G3.

## Decisions (need the user at G1)
- D1 Plain `grind` is the board; no new command for it.
- D2 `grind edit` is removed; `grind code` replaces it.
- D3 Follow-on-save of *other* problems' files is removed: read leads, so saving a file write did not open does nothing. Alternative kept out: read follows any save (mixes two leaders).
- D4 The `e` / editor keys in read are removed; editing happens only in `grind code`. Alternative: keep `e` as an in-place fallback (two ways to edit, and it would fight the write lock).

## Jev
R1 verb: shall 0.80 (jev). R3 verb: unsure 0.58 should (jev) -> chief: shall, the banner is the core of the user's ask. R4 asked: yes 0.96 (jev). R5 consistent: yes 0.76 (jev).

## G1
- 2026-12-07 user: "go" (D1-D4 accepted). Interfaces frozen.

## Change log
- 2026-12-07 user: "Rethink of the vocabulary read/write" -> "okay keep the pair grind/grind code". Read side = plain `grind`, write side = `grind code`. Internal names (read/write peers in session.json) unchanged.
- 2026-12-07 user added R8 ("type the number of the LC to go to that problem"). New unit U3 after U1. Chief: Enter confirms because 1 and 11 are both problems. Does not change R1-R7.
- 2026-12-07 user extended R8 to all LeetCode numbers ("Not just the 167, all the leetcode questions"), chose option a) index-only page -> R9 added to U3. Problem list tabs stay Grind 75 / NeetCode 150; the extra problems are reached by number.
- 2026-12-07 U1 (e9d6b92) deviations accepted by chief, none change what the user asked: `claim_write(editor: &str)` derives `Swap` from the editor name (nvim -> socket ~/.grind-tui/nvim.sock; code/cursor/zed/subl/emacsclient -> CLI; else Restart); banner is a row under the top bar on the problem page only, text "Run grind code in another pane to start coding · Y copy"; poll tick 500 ms (existing idle tick); verify `drive.py` gained a `peer` step. `cli::pick_editor` + `cli::configured_editor` kept for U2.
- 2026-12-07 interface change (raised by U2, approved by chief, does not change what the user asked: it makes R4's "quit <editor> to switch" accurate): `WritePeer.open: Option<String>` (slug the editor actually shows), written by `grind code` via new `session::set_open(Option<&str>)`. Board shows "✎ writing X in <editor>" when open == problem; with Swap::Restart and open != problem, "quit <editor> to switch to Y". U2 may edit `src/session.rs` and the banner in `src/tui/problem_view.rs` for this.

## G2 log
- U1 e9d6b92 review (u1-review): pass. F1 corrupt session.json drops live claim: correctness, reproduced. F3 claim swallows IO error: correctness, not run. F4 stale problem after board crash: correctness, routed to U2. F1+F3 fix routed to U2 executor (owns session.rs edits). F2 reused-PID no hint, F5 `grind edit` clap error: polish, not fixed (stop rule), listed for the user. Proof: .audit/proof/u1-review/.
- U2 code-pane b6dd54c+463f2b0 (incl. option B + F1/F3 fixes) review (u2-review): pass, no correctness/data-loss/crash findings; jev unavailable for reviewer (decided by hand). Polish, listed for user, not fixed: Ctrl-C goes to nvim not grind code; after board kill -9 grind code waits only once editor quits; kill -9 of grind code leaves nvim child; second grind code within ~250 ms of stopping the first may be refused; footer still says "Y copy grind code" while a writer is attached. Not verified: real GUI editors (Swap::Cli). Proof: code-pane/.audit/proof/u2-review/. Merge into read-write after U3 commits.

## G3 integration (chief, merged read-write = 07bb40b + code-pane 463f2b0)
- cargo test 161 passed. Two-pane run with real nvim, `.audit/proof/g3/g3.sh nvim` -> `.audit/proof/g3/nvim/transcript.txt` + PNGs: grind code waits, then "Pick a problem"; board `1` Enter -> two-sum, nvim buffer two-sum.js, banner "✎ writing two-sum in nvim"; `20` Enter from the problem page -> nvim buffer valid-parentheses.js; :w correct solution -> board ✓ 18/18; `6` Enter -> index-only Zigzag page (nvim keeps valid-parentheses open); `20` Enter back; second grind code refused exit 1; :q -> grind code exits 0; no socket left.
- U3 07bb40b review (u3-review): pass, no correctness/data-loss/crash. Polish: 80x24 problem footer truncates "0-9 go to #". Not verified: gen_index.py re-run by reviewer, real browser for `o`. Proof: .audit/proof/u3-review/.

## Traceability
| req | unit | proof | status |
|---|---|---|---|
| R1 | U1 e9d6b92 + F1/F3 fix 463f2b0 | u1-review/review*.txt, g3 | met (G2/G3) |
| R2 | U2 b6dd54c | u2-review, g3 second-code-refused | met |
| R3 | U1 + option B 463f2b0 | g3 PNGs (banner) | met |
| R4 | U2 b6dd54c, 463f2b0 | g3 nvim swap; u2-review stub restart | met for nvim + Restart; Swap::Cli (VS Code etc.) not verified |
| R5 | U1/U2 | g3 ✓ 18/18 after :w | met |
| R6 | U2 | g3 Waiting/Pick | met |
| R7 | U1, F4 | u1-review kill -9, u2 f1-f4 | met |
| R8 | U3 07bb40b | u3-review goto/edge, g3 | met |
| R9 | U3 07bb40b | u3/gen_index.txt, g3 Zigzag page | met (real browser not verified) |
G4 (user acceptance): pending.
Polish not fixed (stop rule): reused PID no hint; `grind edit` clap error; Ctrl-C goes to nvim; grind code waits for editor quit after board crash; kill -9 grind code leaves nvim; restart within ~250 ms refused; footer "Y copy grind code" while attached; 80x24 footer truncates go-to hint; catalog difficulties drifted from LeetCode (e.g. Add Binary). README still describes the old app.
