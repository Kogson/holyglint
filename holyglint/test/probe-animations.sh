#!/bin/bash
# Pictures of the animations at some moments, and what each costs while nothing else moves.
# OUT=folder for the pictures. COST=1 measures instead. LOOKS="Shine four" only looks at these. WIN=another window to show.
unset COSMIC_BACKEND DISPLAY; T=$(dirname "$(realpath "$0")"); cd ~
K=$XDG_CONFIG_HOME/cosmic/com.system76.CosmicComp/v1; case "$K" in "$TEST_DIR"/*) ;; *) echo "not in the test window"; exit 1;; esac
set_glint() { mkdir -p "$K"; echo "$1" > "$K/.new"; mv "$K/.new" "$K/glint"; sleep 0.6; }
shots() { for i in 1 2 3 4 5 6; do timeout 3 ~/.local/share/edge-shine/venv/bin/python "$T/shot.py" "$OUT/$1-$i.png" >/dev/null; sleep 0.2; done; }
comp=$(for p in $(pgrep cosmic-comp); do tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "TEST_DIR=$TEST_DIR" && echo "$p"; done | head -1)
ticks() { awk '{print $14 + $15}' "/proc/$comp/stat"; }
cost() { local a; a=$(ticks); sleep 7; echo "cost of $1: $(awk "BEGIN {print ($(ticks) - $a) / 7}") % of one core"; }
cosmic-bg 2>/dev/null & cosmic-panel >/dev/null 2>&1 & sleep 1; GDK_BACKEND=wayland /usr/bin/python3 "${WIN:-$T/win.py}" 2>/dev/null & sleep 5
base='bar_outline: true, color: (1.0, 1.0, 1.0), light: (0.4, 0.0), range: 3.0'
more='(animation: Rainbow, place: (0.9, 0.5)), (animation: Shine, place: (0.1, 0.9)), (animation: Pulse, place: (0.0, 0.2))'
for look in ${LOOKS:-Off Shine Gleam Pulse Rainbow four}; do
    case $look in
        Off) set_glint "($base)";; # like a file from before there were animations
        four) set_glint "($base, animation: Shine, more_lights: [$more])";;
        *) set_glint "($base, animation: $look)";;
    esac
    if [ -n "$COST" ]; then cost "$look"; else shots "$look"; fi
done
kill $(jobs -p) 2>/dev/null
