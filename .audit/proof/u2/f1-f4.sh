#!/usr/bin/env bash
# F1: a corrupt session.json while a board runs must not let a second board start.
# F4: after kill -9 of the board, grind code ignores the stale problem and waits.
set -u
REPO=$(cd "$(dirname "$0")/../../.." && pwd); G="$REPO/target/release/grind"
H=$(mktemp -d "${TMPDIR:-/tmp}/grind-u2-home-XXXX")
SOCK="grind-u2f-$$"; T() { tmux -L "$SOCK" -f /dev/null "$@"; }
ENV="env -i HOME=$H PATH=$PATH TERM=xterm-256color EDITOR=nvim"
T new-session -d -s g -x 160 -y 30 "$ENV $G"; T set -g remain-on-exit on; sleep 1.5
T send-keys -t g:0.0 Enter; sleep 1
echo "## F1: board open on two-sum; corrupt session.json, then b (board rewrites the problem)"
printf '{"read": {"pi' > "$H/.grind-tui/session.json"
T send-keys -t g:0.0 b; sleep 1
echo "session.json now: $(cat "$H/.grind-tui/session.json")"
echo "## second grind:"
T split-window -t g:0.0 "$ENV sh -c '$G; echo \"[second grind exited \$?]\"; sleep 600'"; sleep 1.5
T capture-pane -p -t g:0.1 | sed '/^$/d'
echo "boards alive: $(pgrep -f "^$G\$" | wc -l | tr -d ' ')"
T kill-pane -t g:0.1
echo "## F4: restore a valid session, reopen two-sum, kill -9 the board, start grind code"
rm "$H/.grind-tui/session.json"; T kill-server; sleep 0.5
T new-session -d -s g -x 160 -y 30 "$ENV $G"; T set -g remain-on-exit on; sleep 1.5
T send-keys -t g:0.0 Enter; sleep 1
BOARD=$(pgrep -f "^$G\$" | head -1); kill -9 "$BOARD"; sleep 0.5
echo "session.json after kill -9: $(tr -d ' \n' < "$H/.grind-tui/session.json")"
T split-window -t g:0.0 "$ENV sh -c '$G code; echo \"[grind code exited \$?]\"; sleep 600'"; sleep 1.5
echo "grind code pane:"; T capture-pane -p -t g:0.1 | sed '/^$/d'
T kill-server; rm -rf "$H"
