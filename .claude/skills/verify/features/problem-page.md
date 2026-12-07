# Problem page

Opening a problem shows a single column like `jest --watch`: the top bar, the session banner, the Description, then the Tests panel whose title names the watched file (`watching ~/.grind-tui/two-sum.js`), then the footer. The footer is the help bar, or a transient message in its place. There is no code preview. The user edits the file in their own editor in another pane; grind-tui runs the tests and shows the result.

## Sub-features

- `layout` Description on top, Tests below it. No Code panel, no `read-only` hint, no editor bar, no raw `Examples` dump.
- `watched-path` the Tests panel's right-hand hint reads `watching ~/.grind-tui/<slug>.js · o hide`. In a narrow pane the path shortens by whole words to `watching <slug>.js`, then `<slug>.js`, then drops, never cutting a word. It is sized as if a run were going, so it does not change during a re-run.
- `readonly` typing on the page changes nothing; `Enter` does nothing.
- `scroll` `j`/`k` scroll the focused panel a line.
- `panel-desc` `p` hides Description on the first press (focus goes to Tests), and shows and focuses it on the next.
- `panel-tests` `o` does the same for Tests.
- `panel-focus` `Tab` toggles focus between Description and Tests. Description has focus on open. Runs started by opening or saving never move focus; only `r` focuses Tests.
- `help-bar` the keys are ordered `r`, `Tab`, `p`, `o`, `b`, `q`, `x`, then `Y copy grind code`, and the bar keeps as many whole items as fit. There are no editor keys: editing happens in `grind code` (see [board-session.md](board-session.md)).
- `messages` `Copied…`, `Marked solved.` and similar messages replace the help bar (wrapping up to 3 rows), never the Tests body. They clear on the next key or after about 4 seconds.
- `seed` opening a problem seeds `<slug>.js` with its JavaScript starter.
- `legacy-state` a `state.json` from the multi-language version (with a `language` field) still loads; the field is dropped on the next save.
- `banner` the row under the top bar is the session banner (see [board-session.md](board-session.md)). `Y` copies `grind code` to the clipboard (`Copied: grind code` in the footer).
- `solved` `x` toggles solved (`Marked solved.`); the top bar pill flips between `TODO` and `SOLVED`.

## How to get to it (user POV)

- From the list, `Enter` on a row. `b` goes back, `q` quits.

## Driving it with drive.py

Preconditions:

- Seed `.grind-tui/state.json` with `{"solved":[1],"last_problem_id":1,"language":"rust"}`; `wait-for 1/167`, then open Two Sum with `key Enter`.

- **Layout.** `wait-for watching ~/.grind-tui/two-sum.js`, `expect You are given an array`, `reject var twoSum`, `reject read-only`, `reject open in`, `reject Examples`.
- **Read only.** `key Enter`, `text zzz`, then `reject zzz` and the file is still the starter.
- **Focus.** Opening runs the suite; `wait-for passed ~ 15`, then `expect-ansi 48;2;255;42;109m Description` (the run did not take focus) and the help bar starts `r run tests • Tab focus • p desc • o tests • b back • q quit`. `key j` hides `You are given an array`, `key k` brings it back; `key Tab` gives `Tests`, `key Tab` gives `Description` again.
- **Collapse.** `key p` shows `Description  p to expand`; `key p` restores it. `key o` shows `Tests  o to expand`; `key o` restores it. `key c` changes nothing.
- **Banner and yank.** `expect Run grind code in another pane to start coding`. `key Y` shows `Copied: grind code` in place of the help bar and `expect-file clipboard.txt ~ grind code`; the next key (`k`) brings the help bar back.
- **No language switch.** `key l` never creates `two-sum.rs`.
- **Legacy state.** After quit, `reject-file .grind-tui/state.json ~ language` and `expect-file .grind-tui/two-sum.js ~ var twoSum = function(nums, target)`.

## Gotchas

- `p` and `o` change focus, so the next `Tab` starts from wherever they left it.
- A message hides the help bar, so assert help-bar labels only after a key has cleared it.
- `clipboard.txt` comes from the `pbcopy` stub; the real clipboard is never touched.
