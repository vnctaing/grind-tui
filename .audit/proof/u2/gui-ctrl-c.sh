#!/usr/bin/env bash
# GUI editor path (stub `code` that records calls and returns at once) and Ctrl-C release.
set -u
REPO=$(cd "$(dirname "$0")/../../.." && pwd); G="$REPO/target/release/grind"
H=$(mktemp -d "${TMPDIR:-/tmp}/grind-u2-home-XXXX"); mkdir -p "$H/bin"
printf '#!/bin/sh\necho "code $*" >> "$HOME/launched.txt"\n' > "$H/bin/code"; chmod +x "$H/bin/code"
SOCK="grind-u2g-$$"; T() { tmux -L "$SOCK" -f /dev/null "$@"; }
ENV="env -i HOME=$H PATH=$H/bin:$PATH TERM=xterm-256color VISUAL=code"
T new-session -d -s g -x 200 -y 40; T set -g remain-on-exit on
T respawn-pane -k -t g:0.0 "$ENV sh -c '$G code; echo \"[grind code exited \$?]\"; sleep 600'"
T split-window -h -t g:0.0 "$ENV $G"; sleep 1.5
T send-keys -t g:0.1 Enter; sleep 1.5
T send-keys -t g:0.1 b j Enter; sleep 1.5
echo "=== code pane after board opened two-sum, then valid-parentheses"; T capture-pane -p -t g:0.0 | sed '/^$/d'
echo "=== launched.txt (calls to the code CLI)"; sed "s#$H#\$HOME#" "$H/launched.txt"
echo "=== session.json write side while running"; python3 -c "import json;print(json.load(open('$H/.grind-tui/session.json'))['write'])"
T send-keys -t g:0.0 C-c; sleep 1
echo "=== after Ctrl-C in the code pane"; T capture-pane -p -t g:0.0 | sed '/^$/d'
echo "=== session.json write side after Ctrl-C"; python3 -c "import json;print(json.load(open('$H/.grind-tui/session.json'))['write'])"
T kill-server; rm -rf "$H"
