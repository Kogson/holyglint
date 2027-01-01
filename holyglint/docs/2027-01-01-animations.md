# Animated lights

**Why:** the light should make the desktop feel alive. It is decoration, not a signal.

**What:** each light gets an animation, off by default, and a speed.
- **Shine:** a bright streak runs through the glint and its reflection, and then there is a break. The first version ran around the whole window, which was too much. The rest of the glint is darker meanwhile, or the streak could not be seen in a white light.
- **Gleam:** the glint flashes up brighter, whiter and longer, once more but weaker, and then there is a break.
- **Pulse:** the glint slowly gets brighter and dimmer.
- **Rainbow:** the colors spread along the glint and flow through it, instead of the light's own color.

**Rules**
- One animation for each light. Lights with different ones can be mixed.
- It follows "Shines on" like everything else of the light, and the preview moves too.
- A new picture only when it looks different: none during a break, about 30 a second for the slow ones (Pulse, Rainbow), 60 at most, and none for it on a screen with a fullscreen window.
- With no animation the desktop draws exactly as much as before: nothing while nothing changes.
- Older versions read the same settings and show the light without its animation.

**Approaches:** (1) always moving: **picked**, that is the look that was asked for. (2) Only when a window opens or gets the focus: calmer and free in between, but not that look. (3) Moving the light itself around the screen: needs no new drawing, but gives neither a shine nor a rainbow.

**Not now:** several animations on one light, sparkles, own rainbow colors, reacting to music.

**To check before it is installed:** what it costs while nothing else moves, and that a fullscreen window is left alone.
