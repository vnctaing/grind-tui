# grind-tui

Practise Grind 75 and NeetCode 150 in your terminal, offline, in JavaScript.

`grind` shows the problem and runs its tests. `grind code` opens your editor beside it. Save the file and the result shows up in the board.

```
┌ grind ─────────────────────────────┐┌ grind code ───────────────────────┐
│ 20 Valid Parentheses  Easy         ││ var isValid = function(s) {       │
│ ✎ writing valid-parentheses in nvim││   const stack = [];               │
│                                    ││   ...                             │
│ Description                        ││                                   │
│ Given a string s containing ...    ││                                   │
│                                    ││                                   │
│ Tests                              ││                                   │
│ ✓ 18/18 passed  94ms · 15:07:38    ││ :w                                │
└────────────────────────────────────┘└───────────────────────────────────┘
```

## Features

- **167 problems**: Grind 75 and NeetCode 150, with their statements and JavaScript starter code built in.
- **Offline tests**: 160 problems have a test suite of 10 to 20 cases that runs on your machine. The 7 premium NeetCode problems have none.
- **Two panes**: pick a problem in `grind`, write it in `grind code`. Your editor follows the problem you open.
- **Run on save**: saving the solution file runs its tests. The result shows the first failing case, with expected and actual values and where they first differ.
- **Go to any number**: type a LeetCode number, such as `1` then Enter, to open that problem. Problems that are not available offline show their title, difficulty and LeetCode link, and ask you to log in with your LeetCode tokens.

## Install

Requires [Node.js](https://nodejs.org) 20 or newer, which runs your solutions.

Build from source:

```bash
git clone https://github.com/vnctaing/grind-tui.git
cd grind-tui
cargo build --release
cp target/release/grind ~/.local/bin/   # or any folder on your PATH
```

Homebrew (`brew install vnctaing/tap/grind-tui`) still ships an older release without `grind code` or offline tests.

## Quick start

Split your terminal into two panes (in tmux, Herdr, iTerm2 or any multiplexer).

1. In the left pane, start the board:

   ```bash
   grind
   ```

2. In the right pane, start the editor pane:

   ```bash
   grind code
   ```

3. In `grind`, open a problem: move with `j`/`k` and press Enter, or type its number and press Enter.
4. Your editor opens the solution file in the right pane. Write the solution and save.
5. The Tests panel in `grind` shows the result.

Open another problem in `grind` and the editor switches to it.

## Commands

| Command | What it does |
|---|---|
| `grind` | Open the board. |
| `grind <slug or number>` | Open the board on one problem, for example `grind two-sum` or `grind 1`. |
| `grind --list grind75` | Show only Grind 75 (`all`, `grind75` or `neetcode150`). |
| `grind --difficulty easy` | Show only one difficulty (`easy`, `medium` or `hard`). |
| `grind code` | Run your editor on the problem open in `grind`. |
| `grind code --editor hx` | Same, with a chosen editor for this session. |
| `grind test <slug>` | Run a problem's tests and print the result. Takes a slug, a LeetCode number or a path to a `.js` file. |

Only one `grind` and one `grind code` run at a time. A second one refuses to start.

## Keys

**List**

| Key | Action |
|---|---|
| `j` / `k` | Move down / up |
| `Enter` | Open the problem |
| `/` | Search by title or number |
| `Esc` | Clear the search |
| `0`-`9` | Go to a LeetCode number (Enter opens, Esc cancels) |
| `t` | Switch list: all, Grind 75, NeetCode 150 |
| `x` | Mark solved |
| `q` | Quit |

**Problem**

| Key | Action |
|---|---|
| `r` | Run the tests |
| `Tab` | Move focus between the description and the tests |
| `p` / `o` | Hide or show the description / the tests |
| `x` | Mark solved or unsolved |
| `Y` | Copy `grind code` to the clipboard |
| `0`-`9` | Go to a LeetCode number |
| `b` | Back to the list |
| `q` | Quit |

## Editors

`grind code` picks its editor from `--editor <cmd>`, then `$VISUAL`, then `$EDITOR`, then the first terminal editor in `~/.grind-tui/editors.json`, then `nvim`. For example, `grind code --editor code` uses VS Code for that session.

How the editor follows the problem open in `grind`:

| Editor | Switching problems |
|---|---|
| nvim | The new file opens in the running nvim. |
| VS Code, Cursor, Zed, Sublime, emacsclient | The new file opens in the running editor window. |
| Any other editor (vim, helix, nano, ...) | `grind` shows "quit vim to switch". When you quit, `grind code` reopens on the new problem. |

To stop `grind code`, quit the editor while `grind` still shows the same problem. Ctrl-C also works, except while a terminal editor such as nvim has the pane, because the editor receives it.

## Files

Everything lives in `~/.grind-tui/`:

| File | Contents |
|---|---|
| `<slug>.js` | Your solution, created with the starter code the first time you open the problem. |
| `state.json` | Solved problems and the last problem you opened. |
| `session.json` | Which `grind` and `grind code` are running, and the open problem. |
| `editors.json` | Editor commands. |

## Development

```bash
cargo test                                   # Rust tests
node scripts/tests.mjs check                 # check every offline suite
node scripts/tests.mjs run two-sum my.js     # run one suite against a file
```

Suites live in `data/tests/<slug>.json`, with a reference solution in `scripts/refs/<slug>.js`. Expected outputs come from running the reference, and `check` makes sure the reference passes and the empty starter fails.

## License

MIT
