#!/bin/sh
set -eu
export AARDVARKLAND_SAVE_DIR="$(mktemp -d)/campaign smoke test"
"$1" > /tmp/anthill-menu-smoke.log 2>&1 &
game=$!
trap 'kill "$game" 2>/dev/null || :; wait "$game" 2>/dev/null || :' EXIT
window=$(timeout 18 xdotool search --sync --onlyvisible --name '^Aardvarkland: Anthill$' | head -1)
[ -n "$window" ]
xdotool windowfocus --sync "$window"
# Wait for the menu, then start a campaign using actual window system input.
for attempt in 1 2 3 4 5 6 7 8 9 10; do
    sleep 0.3
    xdotool keydown Return; sleep .08; xdotool keyup Return
    if [ -s "$AARDVARKLAND_SAVE_DIR/campaign-v1.txt" ]; then break; fi
done
test -s "$AARDVARKLAND_SAVE_DIR/campaign-v1.txt"
xdotool key Tab
xdotool keydown w; sleep .15; xdotool keyup w
xdotool key Tab
kill -0 "$game"
echo 'Opened the visible game, focused it, started a campaign through the menu and toggled the automap.'
