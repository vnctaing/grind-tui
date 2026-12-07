#!/usr/bin/env bash
# Two-pane proof for `grind code`: real grind board + real grind code in one tmux
# window, temp HOME, private tmux server. Usage: two-pane.sh nvim|restart
set -u
MODE=${1:?nvim or restart}
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
OUT="$REPO/.audit/proof/g3/$MODE"
rm -rf "$OUT"; mkdir -p "$OUT"
(cd "$REPO" && cargo build --release -q) || exit 1
H=$(mktemp -d "${TMPDIR:-/tmp}/grind-u2-home-XXXX")
mkdir -p "$H/bin"
cat > "$H/bin/stub-editor" <<'STUB'
#!/bin/sh
echo "stub-editor has $(basename "$1") open. Press Enter to quit."
read _
STUB
chmod +x "$H/bin/stub-editor"
EDITOR_CMD=nvim; [ "$MODE" = restart ] && EDITOR_CMD=stub-editor
SOCK="grind-g3-$$"
T() { tmux -L "$SOCK" -f /dev/null "$@"; }
ENV="env -i HOME=$H PATH=$H/bin:$PATH TERM=xterm-256color EDITOR=$EDITOR_CMD"
G="$REPO/target/release/grind"
N=0
LOG="$OUT/transcript.txt"; : > "$LOG"
shot() { # shot NAME PANE
  N=$((N+1)); local f; f=$(printf "%s/%02d-%s" "$OUT" "$N" "$1")
  sleep "${3:-1.2}"
  T capture-pane -p -t "$2" > "$f.txt"
  T capture-pane -p -e -t "$2" > "$f.ansi"
  freeze --language ansi --output "$f.png" < "$f.ansi" >/dev/null 2>&1
  { echo "=== $N $1 (pane $2)"; sed -e :a -e '/^\n*$/{$d;N;ba' -e '}' "$f.txt"; } >> "$LOG"
}
say() { echo "### $*" >> "$LOG"; }
keys() { T send-keys -t "$1" "${@:2}"; }

T new-session -d -s g -x 220 -y 50
T set -g remain-on-exit on
T set -g escape-time 0
say "pane g:0.0 = grind code (EDITOR=$EDITOR_CMD), started before any board"
T respawn-pane -k -t g:0.0 "$ENV sh -c '$G code; echo \"[grind code exited \$?]\"; sleep 600'"
shot code-waiting g:0.0
say "pane g:0.1 = grind (the board)"
T split-window -h -t g:0.0 "$ENV $G"
shot board-list g:0.1; shot code-pick g:0.0 0.2
say "board: type 1 Enter (go to #1)"
T send-keys -t g:0.1 -l "1"; shot board-goto-prompt g:0.1 0.5; keys g:0.1 Enter
shot board-two-sum g:0.1; shot code-two-sum g:0.0 0.5
if [ "$MODE" = nvim ]; then
  keys g:0.0 Escape ; T send-keys -t g:0.0 -l ":echo 'buffer: ' . expand('%:t')"; keys g:0.0 Enter
  shot nvim-buffer-two-sum g:0.0 0.5
fi
say "board: type 20 Enter from the problem page (valid-parentheses)"
T send-keys -t g:0.1 -l "20"; keys g:0.1 Enter
shot board-valid-parentheses g:0.1 2
if [ "$MODE" = nvim ]; then
  keys g:0.0 Escape ; T send-keys -t g:0.0 -l ":echo 'buffer: ' . expand('%:t')"; keys g:0.0 Enter
  shot nvim-buffer-valid-parentheses g:0.0 0.5
  say "nvim: replace the buffer with a correct solution and :w"
  cat > "$H/solution.js" <<'JS'
var isValid = function(s) {
  const pair = { ')': '(', ']': '[', '}': '{' };
  const stack = [];
  for (const c of s) {
    if (pair[c]) { if (stack.pop() !== pair[c]) return false; } else stack.push(c);
  }
  return stack.length === 0;
};
JS
  T send-keys -t g:0.0 -l ":%!cat $H/solution.js"; keys g:0.0 Enter
  T send-keys -t g:0.0 -l ":w"; keys g:0.0 Enter
  shot nvim-saved g:0.0 0.5; shot board-after-save g:0.1 3
  say "board: 6 Enter -> index-only page; grind code should say Pick a problem"
  T send-keys -t g:0.1 -l "6"; keys g:0.1 Enter
  shot board-unlisted-6 g:0.1 1; shot code-after-unlisted g:0.0 1
  say "board: 20 Enter back to valid-parentheses"
  T send-keys -t g:0.1 -l "20"; keys g:0.1 Enter
  shot board-back-20 g:0.1 1.5; shot code-back-20 g:0.0 0.5
  say "a second grind code in a third pane"
  THIRD=$(T split-window -v -P -F '#{pane_id}' -t g:0.0 "$ENV sh -c '$G code; echo \"[second grind code exited \$?]\"; sleep 600'")
  CODE=$(T display -p -t g:0.0 '#{pane_id}')
  shot second-code-refused "$THIRD" 1.5
  T kill-pane -t "$THIRD"
  say "nvim: :q on the problem the board shows"
  T send-keys -t g:0.0 -l ":q"; keys g:0.0 Enter
  shot code-after-quit g:0.0 1
else
  shot code-still-two-sum g:0.0 0.2
  say "stub editor: Enter (user quits it)"
  keys g:0.0 Enter
  shot code-reopened g:0.0 1; shot board-after-reopen g:0.1 0.2
  say "stub editor: Enter again, board still on valid-parentheses"
  keys g:0.0 Enter
  shot code-exits g:0.0 1
fi
say "session.json after grind code exited:"
cat "$H/.grind-tui/session.json" >> "$LOG"; echo >> "$LOG"
say "nvim socket left behind: $(ls "$H/.grind-tui/" | grep -c sock || true)"
T kill-server; rm -rf "$H"
echo "$OUT"
