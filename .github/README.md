# HolyGlint

A light that glints on the outlines of your [COSMIC](https://system76.com/cosmic) desktop. Windows, the bar and popups all face the same lights, so the glint slides along their edges when you move a window or a light.

![The light moves around the screen and the glint on every outline follows it](../holyglint/docs/glint.gif)

You change it in the HolyGlint app, and the desktop follows right away:

- **Lights:** up to 4, each with its own place, look, and things it shines on
- **Look:** your own color, brightness, length and softness
- **Animation:** a light can shine, gleam, pulse or flow through the colors of the rainbow, at your own speed
- **Distance:** light gets darker the farther it travels, like real light. You choose how far it reaches and how strongly it fades
- **Reflection:** a second glint on the opposite side, with its own strength, length and color
- **Place:** drag a light to any place on a small copy of your desktop, with center lines it can snap to, or set it with two sliders
- **Where:** windows, the bar and popups, each on or off
- **Bar outline:** a line around the bar, for bars without their own outline. You choose its color, and how much it fades out towards the bottom

> [!NOTE]
> This is an early version. So far it has been tested on one PC (Pop!_OS 24.04, Nvidia).

## Before you install

COSMIC has no plugins for something like this. HolyGlint is therefore its own build of [cosmic-comp](https://github.com/pop-os/cosmic-comp), the program that draws the COSMIC desktop, with the glint added. It does not replace your normal COSMIC: it sits next to it as a second choice on the login screen.

You need Pop!_OS 24.04 with the same cosmic-comp version that HolyGlint is based on. To check yours:

```sh
dpkg-query -W cosmic-comp
```

The part after the last `~` has to match [`holyglint/based-on`](../holyglint/based-on). The installer checks this too, and stops if they differ.

## Install

1. Install the packages needed for building, then [Rust](https://rustup.rs):

   ```sh
   sudo apt install curl git build-essential pkg-config libudev-dev libgbm-dev libxkbcommon-dev libegl1-mesa-dev libwayland-dev libinput-dev libdbus-1-dev libsystemd-dev libseat-dev libdisplay-info-dev libpixman-1-dev
   ```

2. Download and build HolyGlint. The first build takes a while. Everything goes into your home folder.

   ```sh
   git clone --depth 1 https://github.com/Kogson/holyglint
   cd holyglint
   ./holyglint/install.sh
   ```

3. Add it to the login screen. The installer prints this command for you:

   ```sh
   sudo cp ~/.local/share/holyglint/holyglint.desktop /usr/share/wayland-sessions/
   ```

4. Log out, pick **COSMIC HolyGlint** on the login screen and log in.

## Use

Open **HolyGlint** from the app library. Changes show up immediately and are saved.

![The HolyGlint app with a light in all colors of the rainbow and a pink one, and their glint on the windows and the bar](../holyglint/docs/screenshot.png)

To place the light, drag the dot in the preview, or use **Light X** and **Light Y**. **Center lines** shows the middle of the screen. While it is on, the dot snaps to a line when you get close.

**+** next to **Lights** adds another light. The options in the same box belong to the light that is selected, and you can select one in the list or by clicking its dot. Where two lights meet, the glint gets brighter and their colors mix.

**Range** is how far a light reaches, and **Falloff** is how much darker it gets on the way. With a falloff of 0 %, every window is lit the same, no matter how far away it is.

**Animation** makes the selected light move. **Shine** sends a bright streak through the glint, **Gleam** makes it flash up, **Pulse** makes the glint darker and brighter again, and **Rainbow** lets all colors flow along it instead of the light's own one. Each light has its own animation and speed, so you can mix them. While something is animated, the desktop draws up to 60 pictures a second, which takes some power. It rests on a screen with a fullscreen window.

The reflection has the same color as its light, and the bar's outline the same as your windows, until you click their color and choose another one. **Like the light** and **Like windows** bring that back.

**Pick from screen** takes any color you can see. The magnifier is live, so you can also pick from a video. Click to take the color, or press Esc to cancel.

To see the light on other windows, press **+ click me!** on the preview's bar. You can move the windows, resize them at their edges, and close them. They are only there to try things out, and are not saved.

**Reset** brings back the defaults. If that was a mistake, press **Undo reset** before you change anything else.

To go back to normal COSMIC, log out and pick **COSMIC** on the login screen.

## After a COSMIC update

When cosmic-comp is updated, your HolyGlint build no longer matches the rest of the desktop. The HolyGlint login then starts normal COSMIC, so you can always log in, just without the glint. To get it back, update HolyGlint in the folder you downloaded:

```sh
git pull
./holyglint/install.sh
```

If the installer says the versions differ, HolyGlint has not been updated for the new COSMIC yet.

## If something goes wrong

- **No glint, and the app says "This is normal COSMIC":** either you picked COSMIC on the login screen, or COSMIC was updated (see above).
- **No glint, and no message in the app:** check that **Glint** and the switches next to **Shines on** are on.
- **The desktop crashes right after login:** log in again right away. If the last start was less than 30 seconds ago, HolyGlint starts normal COSMIC instead. Or pick **COSMIC** on the login screen.

Please report problems [here](https://github.com/Kogson/holyglint/issues), not to System76, even if they look like a COSMIC bug. Include your graphics card, the output of `dpkg-query -W cosmic-comp`, and the messages from `journalctl -b _COMM=cosmic-comp`. Read through them first, because they can contain window titles or file names.

## Known limits

- Only for COSMIC on Pop!_OS 24.04. The installer relies on its packages.
- Popups only get a glint if they tell COSMIC about their rounded corners.

## With Kosmic

HolyGlint is also a part of [Kosmic](https://github.com/Kogson/Kosmic), together with other apps for COSMIC. Its menu there is the same one. If you have Kosmic, add HolyGlint with `kosmic/install.sh holyglint` instead of installing it from here.

## Remove

Log in to normal COSMIC first, then:

```sh
sudo rm /usr/share/wayland-sessions/holyglint.desktop
rm -r ~/.local/share/holyglint
rm ~/.local/share/applications/io.github.kogson.HolyGlint.desktop
rm ~/.local/share/icons/hicolor/scalable/apps/io.github.kogson.HolyGlint.svg
rm -rf ~/.config/cosmic/io.github.kogson.HolyGlint ~/.config/cosmic/com.system76.CosmicComp/v1/glint
```

## For developers

| Where | What |
|---|---|
| `holyglint/src/lib.rs` | the menu, which Kosmic shows too |
| `holyglint/src/color.rs`, `pick.rs` | the color picker, and picking from the screen |
| `holyglint/src/preview.rs`, `windows.rs` | the preview, and the windows in it |
| `holyglint/src/main.rs` | its own window |
| `holyglint/session/` | the login entry, and the fallback to normal COSMIC |
| `holyglint/test/` | [tests](../holyglint/test/README.md) that run in a sealed window |
| `holyglint/docs/design.md` | what was decided, and why |
| `cosmic-comp-config/src/glint.rs` | the settings, and the math the app and the desktop share |
| `src/backend/render/wayland/glint.rs`, `src/backend/render/shaders/rounded_outline.frag` | drawing the glint |

Everything else is cosmic-comp at the commit named in `holyglint/based-on`, and [its own README](../README.md) covers it. The app writes its settings to the key `glint` next to COSMIC's own display settings, and the desktop watches that key.

Run the unit tests with:

```sh
cargo test -p holyglint
cargo test -p cosmic-comp-config
```

## License

[GPL-3.0-only](../LICENSE), like cosmic-comp, which is made by System76 and its contributors. HolyGlint is not affiliated with System76.

The wallpaper in the pictures is by System76, from [cosmic-wallpapers](https://github.com/pop-os/cosmic-wallpapers), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
