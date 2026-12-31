# Animated lights

**Why:** the light should make the desktop feel alive. It is decoration, not a signal.

**What:** each light gets an animation, off by default, and a speed.
- **Shine:** a bright streak starts where the light hits the outline, runs down both sides, meets at the opposite side, pauses, and starts again.
- **Pulse:** the glint slowly gets brighter and dimmer.
- **Rainbow:** the colors spread along the glint and flow through it, instead of the light's own color.

**Rules**
- One animation for each light. Lights with different ones can be mixed.
- It follows "Shines on" like everything else of the light, and the preview moves too.
- About 60 pictures a second at most, and none for it on a screen with a fullscreen window.
- With no animation the desktop draws exactly as much as before: nothing while nothing changes.
- Older versions read the same settings and show the light without its animation.

**Approaches:** (1) always moving: **picked**, that is the look that was asked for. (2) Only when a window opens or gets the focus: calmer and free in between, but not that look. (3) Moving the light itself around the screen: needs no new drawing, but gives neither a shine nor a rainbow.

**Not now:** several animations on one light, sparkles, own rainbow colors, reacting to music.

**To check before it is installed:** what it costs while nothing else moves, and that a fullscreen window is left alone.
