`try.sh` runs HolyGlint's COSMIC in a sealed window on your desktop. Never start a second cosmic-comp without it: it would take over your real session's settings.

- `try.sh`: opens it with the app and a window to play with
- `try.sh live.sh`: asks you to drag and resize a window, and checks the glint in every frame
- `try.sh "$PWD/probe-animations.sh"`: pictures of the animated lights, or what they cost with `COST=1`
- `probe-*.sh`: automatic checks, driven by the simulated mouse in `mouse.py`

Not packaged yet: they need a Python environment with pywayland, numpy and generated Wayland protocols in `~/.local/share/edge-shine`.
