# Problem page

Opening a problem shows a single column like `jest --watch`: the top bar, the Description, then the Tests panel whose title names the watched file (`watching ~/.grind-tui/two-sum.js`), then the help bar. There is no code preview. The user edits the file in their own editor in another pane; grind-tui runs the tests and shows the result.

## Sub-features

- `layout` Description on top, Tests below it. No Code panel, no `read-only` hint, no editor bar, no raw `Examples` dump.
- `watched-path` the Tests panel title reads `watching ~/.grind-tui/<slug>.js · o hide`.
- `readonly` typing on the page changes nothing; `Enter` does nothing.
- `scroll` `j`/`k` scroll the focused panel a line.
- `panel-desc` `p` focuses, then collapses, then expands Description.
- `panel-tests` `o` does the same for Tests.
- `panel-focus` `Tab` toggles focus between Description and Tests. A finished run moves focus to Tests.
- `seed` opening a problem seeds `<slug>.js` with its JavaScript starter.
- `legacy-state` a `state.json` from the multi-language version (with a `language` field) still loads; the field is dropped on the next save.
- `yank` `Y` copies `nvim <path>` to the clipboard (`Copied: nvim …`).
- `solved` `x` toggles solved (`Marked solved.`); the top bar pill flips between `TODO` and `SOLVED`.

## How to get to it (user POV)

- From the list, `Enter` on a row. `b` goes back, `q` quits.

## Driving it with drive.py

Preconditions:

- Seed `.grind-tui/state.json` with `{"solved":[1],"last_problem_id":1,"language":"rust"}`; `wait-for 1/167`, then open Two Sum with `key Enter`.

- **Layout.** `wait-for watching ~/.grind-tui/two-sum.js`, `expect You are given an array`, `reject var twoSum`, `reject read-only`, `reject open in`, `reject Examples`.
- **Read only.** `key Enter`, `text zzz`, then `reject zzz` and the file is still the starter.
- **Focus.** Opening runs the suite; `wait-for passed ~ 15`, then `expect-ansi 48;2;255;42;109m Tests`. `key Tab` gives `Description`; `key j` hides `You are given an array`, `key k` brings it back; `key Tab` gives `Tests` again.
- **Collapse.** `key p p` shows `Description  p to expand`; `key p` restores it. `key o o` shows `Tests  o to expand`; `key o` restores it. `key c` changes nothing.
- **Yank.** `key Y` shows `Copied: nvim` and `expect-file clipboard.txt ~ two-sum.js`.
- **No language switch.** `key l` never creates `two-sum.rs`.
- **Legacy state.** After quit, `reject-file .grind-tui/state.json ~ language` and `expect-file .grind-tui/two-sum.js ~ var twoSum = function(nums, target)`.

## Gotchas

- `p` and `o` change focus, so the next `Tab` starts from wherever they left it.
- Opening a problem with a suite starts a run, and its end moves focus to Tests. Wait for the result before asserting focus.
- `clipboard.txt` comes from the `pbcopy` stub; the real clipboard is never touched.
