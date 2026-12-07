#!/bin/sh
# Usage: two-boards.sh > two-boards.txt
set -u
BIN="$(cd "$(dirname "$0")/../../.." && pwd)/target/release/grind"
HOME_DIR="$(mktemp -d "${TMPDIR:-/tmp}/grind-u1-home-XXXXXX")"
SOCK="grind-u1-$$"
t() { tmux -L "$SOCK" -f /dev/null "$@"; }

echo "# binary: $BIN"
echo "# HOME:   $HOME_DIR"
t new-session -d -s first -x 100 -y 30 "env HOME=$HOME_DIR TERM=xterm-256color $BIN"
sleep 1.5
FIRST=$(t display -p -t first '#{pane_pid}')
echo "# first grind is running in tmux pane, pid $FIRST"
echo "\$ cat \$HOME/.grind-tui/session.json"
cat "$HOME_DIR/.grind-tui/session.json"; echo

echo "\$ HOME=\$HOME grind    # second board"
HOME="$HOME_DIR" "$BIN"; echo "exit code: $?"

echo "\$ kill -9 $FIRST    # the first board crashes and leaves its claim behind"
kill -9 "$FIRST"; sleep 0.5
echo "\$ cat \$HOME/.grind-tui/session.json"
cat "$HOME_DIR/.grind-tui/session.json"; echo

t new-session -d -s again -x 100 -y 30 "env HOME=$HOME_DIR TERM=xterm-256color $BIN"
sleep 1.5
AGAIN=$(t display -p -t again '#{pane_pid}')
echo "# grind started again in a new tmux pane, pid $AGAIN; its screen:"
t capture-pane -p -t again | sed -n '1,6p'
echo "\$ cat \$HOME/.grind-tui/session.json"
cat "$HOME_DIR/.grind-tui/session.json"; echo
t send-keys -t again q
sleep 0.5
echo "# after q in the new board:"
echo "\$ cat \$HOME/.grind-tui/session.json"
cat "$HOME_DIR/.grind-tui/session.json"; echo

t kill-server 2>/dev/null
rm -rf "$HOME_DIR"
