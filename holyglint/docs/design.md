# HolyGlint design

**Why:** a light that glints on every outline, as an app with settings that other people can use too. What makes it special is one light shared by windows, the bar and popups.

**Approaches:** (1) COSMIC first, own build of its display program plus a settings app: **picked**, because it already worked. (2) A KDE or Hyprland plugin: real plugin systems, but from scratch. (3) Propose it to System76: they decide if and when. Could still follow later.

**Goals:** a small COSMIC app that changes the glint live, without logging out:
glint on/off, color, brightness, length, reflection, light position (drag a dot on a little screen, or two sliders), show on windows / bar / popups.

**Rules**
- Broken or hand-edited settings never crash the desktop or produce garbage: values are limited to their range.
- Stays a separate login entry with the fallback to normal COSMIC. The app says so when the running session has no glint.
- COSMIC's code is GPL-3.0, so HolyGlint is too.
- The preview shows the current wallpaper.
- The windows in the preview can be added, moved, resized and closed. They stay above the bar, so none gets lost, and are gone when the app closes. A closed popup is back the next time the app opens, because + only adds windows. The light only moves when its dot is grabbed, so that a missed window edge can't change it.
- Center lines in the preview are an option, off by default, to help place the light. While they are on, the light jumps onto a line that is closer than 8 pixels. The app keeps this in its own settings, because the display program has no use for it.
- Bar outline: COSMIC can only outline a floating bar all around or not at all. HolyGlint can draw one that fades out towards the bottom, in the color of the active window's outline or an own one. Off by default, and meant for bars whose own outline is off.

**Menu:** fully manual, so there are no presets, only a Reset to the defaults. It can be undone until something else is changed, because a look made by hand is gone otherwise.
- All options are above the preview. The preview always stays in view at the bottom, so every change can be seen.
- Compact enough that nothing scrolls at the normal window size. Only the options scroll, and only in a window that is too small for them.
- One box holds everything that belongs to the selected light, with the lights on top and a heading for each group. What counts for all lights is in its own boxes.
- The button that adds a window stays inside the preview's bar, so the glint on the bar's outline can be seen.
- Colors are RGB only. COSMIC's own picker can't leave out its Hex tab, so the menu gets its own.

**Order of the new menu**, each step is tried out before the next one:
1. Compact menu: no presets, preview at the bottom, Reset, sliders for the light.
2. Color picker: R, G and B as numbers from 0 to 255, and a color field with a hue strip that opens below the color, so it takes no space. Replaces White/Custom and COSMIC's picker.
3. Pick from screen: takes any color that is on the screen right now. A magnifier at the top left of the cursor shows the live pixels and the color under it, and moves to another side where it would not fit. A click takes the color, Esc or a right click cancels. The app captures the screen itself, which COSMIC allows for apps that are not sandboxed.
4. Several lights, up to 4. Each has its own position, color, brightness, length and reflection, and switches for where it shines (windows, bar, popups). That replaces separate looks for windows, bar and popups. The old settings become the first light, and are saved in the same place as before, so a display program that knows only one light keeps showing that one. Where lights meet, the glint gets brighter and their colors mix. A new light starts as a copy of the selected one, next to it.
5. Distance: light gets darker the farther it travels, for every point of an outline on its own, so a window is bright on the near side and dim on the far side. It follows the inverse-square law for a lamp that hangs in front of the screen. Range is the distance where half of the light is left, as a part of the screen's height. Falloff is how much distance counts: 0 % not at all, 100 % like real light, up to 200 %.
6. More options: softness of the glint, length and color of the reflection, color and fade of the bar outline. The two colors follow the light and the windows until they get their own. The length of the reflection is compared to the glint's, so both grow together.
7. Lights that follow the wallpaper: a light picked from the wallpaper is only on while its color is really there, for example the red eyes of a character who blinks in a video. It watches the wallpaper behind the windows, so covering the spot does not switch it off. It looks for the color in a small area, because things in videos drift a little (up to 17 pixels in the one it was made for), and compares colors instead of brightness, because closed eyelids are brighter than red eyes. The display program does this, so it works without the app.

Steps 4 to 7 change the display program, so they need a new login.

Everything that is drawn while something is dragged has to be fast: iced draws on the processor here. The preview and the color field are therefore one finished picture each, painted again only when something in it changes, and the wallpaper is kept in exactly the size it is shown.

After that comes the preview itself, and Kosmic takes over the new version at the very end.

**Animations:** see `2027-01-01-animations.md`.

**Not now:** packages, other desktops, shadows between windows, per-window rules.

**Details:** settings are one key (`glint`) next to COSMIC's own display settings, because those already reach the display program live. The app is a workspace member of the cosmic-comp source, so both use one settings type.
