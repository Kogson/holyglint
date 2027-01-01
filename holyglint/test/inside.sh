#!/bin/bash
# What opens inside the test window: wallpaper, the bar, a small window to drag around and the HolyGlint app.
unset COSMIC_BACKEND DISPLAY; W=$(dirname "$(realpath "$0")")/win.py
cosmic-bg & cosmic-panel & sleep 1
/usr/bin/python3 "$W" & sleep 1.5; "${APP:-$HOME/.local/share/holyglint/holyglint}" &
wait
