// SPDX-License-Identifier: GPL-3.0-only

//! HolyGlint: the settings page for the light that shines on COSMIC's outlines. Its own app and Kosmic show it.
//! The display program watches the same settings and follows every change right away.

pub mod color;
mod pick;
mod picture;
mod preview;
mod wallpaper;
mod windows;

use std::{
    ops::RangeInclusive,
    path::{Path, PathBuf},
    time::Duration,
};

use cosmic::{
    Element,
    app::Task,
    cosmic_config::{self, ConfigGet, ConfigSet},
    iced::{Alignment, Border, Color, Length, Subscription},
    widget::{self, image::Handle},
};
use cosmic_comp_config::{
    CosmicCompConfig,
    glint::{Animation, GlintConfig, Light},
};

pub use pick::pick;

pub const APP_ID: &str = "io.github.kogson.HolyGlint";
/// The display program's settings
const COMP: &str = "com.system76.CosmicComp";
/// Two options fit next to each other from this width on
const WIDE: f32 = 560.0;
/// As wide as the longest label, so what comes after them is in line
const LABEL: Length = Length::Fixed(88.0);

/// Whose color it is
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Of {
    Light,
    Reflection,
    BarOutline,
}

impl Of {
    const ALL: [Self; 3] = [Self::Light, Self::Reflection, Self::BarOutline];
}

#[derive(Debug, Clone)]
pub enum Message {
    Set(GlintConfig),
    /// The selected light looks like this now.
    Light(Light),
    Move(usize, [f32; 2]),
    Select(usize),
    AddLight,
    RemoveLight,
    Reset,
    CenterLines(bool),
    Windows(windows::Change),
    ShowPicker(Option<Of>),
    Color(Of, color::Change),
    /// `None` is the color it has when nothing else is chosen.
    Paint(Of, Option<[f32; 3]>),
    PickFromScreen(Of),
    /// `None` if it was canceled
    Picked(Of, Result<Option<[f32; 3]>, String>),
    Save,
    /// The settings on the disk are different now, maybe from another window.
    Changed,
    CheckWallpaper,
    Wallpaper(Option<Handle>),
}

pub struct Page {
    /// `None` when the settings folder can't be used
    config: Option<cosmic_config::Config>,
    glint: GlintConfig,
    /// The light that the options belong to
    selected: usize,
    /// What Reset replaced, until something else is changed
    before_reset: Option<GlintConfig>,
    /// Lines through the middle of the preview
    center_lines: bool,
    /// The ones in the preview
    windows: windows::Windows,
    /// One for each of [`Of::ALL`]
    pickers: [color::Picker; 3],
    show_picker: Option<Of>,
    picking: bool,
    save_pending: bool,
    problem: Option<String>,
    wallpaper_path: Option<PathBuf>,
    wallpaper: Option<Handle>,
}

const CENTER_LINES: &str = "center_lines";

/// Settings only the app needs, away from the ones the display program reads
fn own_config() -> Result<cosmic_config::Config, cosmic_config::Error> {
    cosmic_config::Config::new(APP_ID, 1)
}

fn draws_glint(exe: &Path) -> bool {
    // Linux adds the note when the program was updated while it runs
    exe.file_name()
        .is_some_and(|name| name == "cosmic-comp" || name == "cosmic-comp (deleted)")
        && !exe.starts_with("/usr/bin")
}

/// HolyGlint's display program, if the desktop runs with it instead of the normal one.
pub fn session() -> Option<PathBuf> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|process| std::fs::read_link(process.path().join("exe")).ok())
        .find(|exe| draws_glint(exe))
}

impl Page {
    fn light(&self) -> Light {
        self.glint.lights[self.selected]
    }

    /// Selects this light, or the last one if there are fewer.
    fn select(&mut self, light: usize) {
        self.selected = light.min(self.glint.lights.len() - 1);
        self.show_colors();
    }

    fn color(&self, of: Of) -> [f32; 3] {
        let light = self.light();
        match of {
            Of::Light => light.color,
            Of::Reflection => light.reflection_color.unwrap_or(light.color),
            Of::BarOutline => self.glint.bar_outline_color.unwrap_or_else(|| {
                let Color { r, g, b, .. } = preview::outline_color(&cosmic::theme::active());
                [r, g, b]
            }),
        }
    }

    fn show_colors(&mut self) {
        for of in Of::ALL {
            let color = self.color(of);
            self.pickers[of as usize].follow(color);
        }
    }

    fn paint(&mut self, of: Of, color: Option<[f32; 3]>) -> Task<Message> {
        let light = &mut self.glint.lights[self.selected];
        match of {
            Of::Light => light.color = color.unwrap_or(light.color),
            Of::Reflection => light.reflection_color = color,
            Of::BarOutline => self.glint.bar_outline_color = color,
        }
        self.change()
    }

    /// Saves at most every 50 ms, so dragging a slider stays smooth.
    fn change(&mut self) -> Task<Message> {
        self.before_reset = None;
        self.show_colors();
        if std::mem::replace(&mut self.save_pending, true) {
            return Task::none();
        }
        cosmic::task::future(async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            Message::Save
        })
    }

    /// Loads the wallpaper when it's a different one than before.
    fn check_wallpaper(&mut self) -> Task<Message> {
        let current = wallpaper::current();
        if current == self.wallpaper_path {
            return Task::none();
        }
        self.wallpaper_path.clone_from(&current);
        cosmic::task::future(async {
            let load = move || current.and_then(|path| wallpaper::load(&path));
            Message::Wallpaper(tokio::task::spawn_blocking(load).await.ok().flatten())
        })
    }

    fn save(&mut self) {
        self.save_pending = false;
        if let Some(config) = &self.config {
            self.problem = config
                .set("glint", &self.glint)
                .err()
                .map(|err| format!("Your changes could not be saved: {err}"));
        }
    }

    /// `login` is what the desktop with the light is called on the login screen.
    pub fn new(login: &str) -> (Self, Task<Message>) {
        let mut page = Self::open(login, cosmic_config::Config::new(COMP, 1));
        let wallpaper = page.check_wallpaper();
        (page, wallpaper)
    }

    /// For settings that are not the ones in use, on this wallpaper. It has no use for [`Page::subscription`], so send
    /// [`Message::Changed`] when something else changed them.
    pub fn own(login: &str, config: cosmic_config::Config, wallpaper: Option<Handle>) -> Self {
        Self {
            wallpaper,
            ..Self::open(login, Ok(config))
        }
    }

    fn open(login: &str, config: Result<cosmic_config::Config, cosmic_config::Error>) -> Self {
        let (config, mut problem) = match config {
            Ok(config) => (Some(config), None),
            Err(err) => (None, Some(format!("Your settings can't be opened: {err}"))),
        };
        if problem.is_none() && session().is_none() {
            problem = Some(format!(
                "This is normal COSMIC, which has no glint. To see your changes, log out and pick {login} on the login screen."
            ));
        }
        let glint = config
            .as_ref()
            .and_then(|config| config.get::<GlintConfig>("glint").ok())
            .unwrap_or_default()
            .clamped();
        let mut page = Self {
            config,
            pickers: Of::ALL.map(|_| color::Picker::new([1.0; 3])),
            glint,
            selected: 0,
            before_reset: None,
            center_lines: own_config()
                .and_then(|config| config.get(CENTER_LINES))
                .unwrap_or(false),
            windows: Default::default(),
            show_picker: None,
            picking: false,
            save_pending: false,
            problem,
            wallpaper_path: None,
            wallpaper: None,
        };
        page.show_colors();
        page
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Set(glint) => {
                self.glint = glint;
                self.select(self.selected);
                self.change()
            }
            Message::Light(light) => {
                self.glint.lights[self.selected] = light;
                self.change()
            }
            Message::Move(light, place) => {
                self.glint.lights[light].place = place;
                self.change()
            }
            Message::Select(light) => {
                if light != self.selected {
                    self.select(light);
                }
                Task::none()
            }
            Message::AddLight => {
                // like the selected one, next to it
                let mut light = self.light();
                light.place[0] += if light.place[0] > 0.8 { -0.15 } else { 0.15 };
                self.glint.lights.push(light);
                self.select(usize::MAX);
                self.change()
            }
            Message::RemoveLight => {
                self.glint.lights.remove(self.selected);
                self.select(self.selected);
                self.change()
            }
            Message::Reset => {
                let before = self.glint.clone();
                let task = self.update(Message::Set(GlintConfig {
                    enabled: before.enabled,
                    ..Default::default()
                }));
                self.before_reset = Some(before);
                task
            }
            Message::CenterLines(on) => {
                self.center_lines = on;
                if let Err(err) = own_config().and_then(|config| config.set(CENTER_LINES, on)) {
                    self.problem = Some(format!("Your changes could not be saved: {err}"));
                }
                Task::none()
            }
            Message::Windows(change) => {
                self.windows.update(change);
                Task::none()
            }
            Message::ShowPicker(show) => {
                self.show_picker = show;
                self.show_colors(); // the desktop's own ones may be different by now
                Task::none()
            }
            Message::Color(of, change) => {
                let before = self.color(of);
                let color = self.pickers[of as usize].update(change);
                if color == before {
                    return Task::none();
                }
                self.paint(of, Some(color))
            }
            Message::Paint(of, color) => self.paint(of, color),
            Message::PickFromScreen(of) => {
                self.picking = true;
                self.show_picker = None;
                cosmic::task::future(async move {
                    let picked = tokio::task::spawn_blocking(pick).await;
                    Message::Picked(of, picked.unwrap_or_else(|err| Err(err.to_string())))
                })
            }
            Message::Picked(of, picked) => {
                self.picking = false;
                match picked {
                    Ok(Some(color)) => return self.paint(of, Some(color)),
                    Ok(None) => {}
                    Err(problem) => self.problem = Some(problem),
                }
                Task::none()
            }
            Message::Save => {
                self.save();
                Task::none()
            }
            Message::Changed => {
                if !self.save_pending
                    && let Some(config) = &self.config
                    && let Ok(glint) = config.get::<GlintConfig>("glint")
                {
                    let glint = glint.clamped();
                    if glint != self.glint {
                        self.before_reset = None;
                        self.glint = glint;
                        self.select(self.selected);
                    }
                }
                Task::none()
            }
            Message::CheckWallpaper => self.check_wallpaper(),
            Message::Wallpaper(picture) => {
                self.wallpaper = picture;
                Task::none()
            }
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            cosmic::iced::time::every(Duration::from_secs(2)).map(|_| Message::CheckWallpaper),
            // Another window may change them too.
            cosmic_config::config_subscription::<_, CosmicCompConfig>("glint", COMP.into(), 1)
                .map(|_| Message::Changed),
        ])
    }

    /// Call this before the window closes.
    pub fn close(&mut self) {
        if self.save_pending {
            self.save();
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let space = cosmic::theme::spacing();
        // The options get the height they need, and the preview the rest, but always enough to be useful.
        widget::responsive(move |size| {
            let preview = (size.height * 0.3).min(260.0);
            let options = widget::column::with_capacity(2)
                .push_maybe(
                    self.problem
                        .as_ref()
                        .map(|text| widget::warning(text.as_str())),
                )
                .push(self.options(size.width >= WIDE))
                .spacing(space.space_xxs);
            // inside, so the scrollbar is next to the options and not on top of them
            let options = widget::container(options).padding([0, space.space_m]);
            widget::column::with_capacity(2)
                .push(
                    widget::container(widget::scrollable(options))
                        .max_height(size.height - preview),
                )
                .push(preview::view(
                    &self.glint,
                    self.selected,
                    self.center_lines,
                    self.windows.list(),
                    // a click next to the color field only closes it
                    self.show_picker.is_none(),
                    self.wallpaper.clone(),
                ))
                .into()
        })
        .into()
    }

    fn options(&self, wide: bool) -> Element<'_, Message> {
        let light = self.light();
        let glint = &self.glint;
        let space = cosmic::theme::spacing();

        let reset = match &self.before_reset {
            Some(before) => {
                widget::button::text("Undo reset").on_press(Message::Set(before.clone()))
            }
            None => widget::button::text("Reset").on_press(Message::Reset),
        };
        let everything = beside(
            vec![
                option(
                    "Glint",
                    widget::toggler(glint.enabled).on_toggle(set(glint, |g, on| g.enabled = on)),
                ),
                option(
                    "Center lines",
                    widget::toggler(self.center_lines).on_toggle(Message::CenterLines),
                ),
                widget::container(reset.height(Length::Fixed(24.0)))
                    .align_right(Length::Fill)
                    .into(),
            ],
            wide,
        );

        let mut lights = widget::row::with_capacity(glint.lights.len() + 4)
            .push(widget::text::heading("Lights").width(if wide { LABEL } else { Length::Shrink }))
            .align_y(Alignment::Center)
            .spacing(if wide {
                space.space_xxs
            } else {
                space.space_xxxs
            });
        for (index, light) in glint.lights.iter().enumerate() {
            lights = lights.push(light_button(index, light.color, index == self.selected));
        }
        if glint.lights.len() < GlintConfig::MAX_LIGHTS {
            let add = widget::button::icon(widget::icon::from_name("list-add-symbolic"))
                .on_press(Message::AddLight);
            lights = lights.push(hint(add, "Add a light"));
        }
        lights = lights.push(widget::space::horizontal());
        if glint.lights.len() > 1 {
            let remove = widget::button::icon(widget::icon::from_name("edit-delete-symbolic"))
                .on_press(Message::RemoveLight);
            lights = lights.push(hint(remove, "Remove this light"));
        }

        let pick = |of| {
            widget::button::text("Pick from screen")
                .on_press_maybe((!self.picking).then_some(Message::PickFromScreen(of)))
        };
        let show = |of: Of| move |open: bool| Message::ShowPicker(open.then_some(of));
        let change = |of| move |change| Message::Color(of, change);
        let picker = &self.pickers[Of::Light as usize];
        let numbers = picker.numbers(change(Of::Light)).push(picker.swatch(
            32.0,
            self.show_picker == Some(Of::Light),
            show(Of::Light),
            change(Of::Light),
            None,
        ));
        let color = if wide {
            widget::row::with_capacity(2)
                .push(option("Color", pick(Of::Light)))
                .push(numbers)
                .align_y(Alignment::Center)
                .spacing(space.space_xs)
                .into()
        } else {
            let numbers = widget::container(numbers).align_right(Length::Fill);
            rows(vec![option("Color", pick(Of::Light)), numbers.into()])
        };
        // A color that is the same as another one until it gets its own.
        let own_color = |of: Of, chosen: bool, same: &'static str| {
            let picker = &self.pickers[of as usize];
            let same = widget::button::text(same)
                .on_press_maybe(chosen.then_some(Message::Paint(of, None)));
            let more = widget::column::with_capacity(2)
                .push(picker.numbers(change(of)))
                .push(widget::row::with_capacity(2).push(pick(of)).push(same))
                .spacing(space.space_xxs);
            // as high as a slider, so the options next to each other are in line
            picker.swatch(
                26.0,
                self.show_picker == Some(of),
                show(of),
                change(of),
                Some(more.into()),
            )
        };

        let slide = |label, range, value, change: fn(&mut Light, f32)| {
            slider(label, range, value, set_light(light, change))
        };
        let toggle = |label, on, change: fn(&mut Light, bool)| {
            option(
                label,
                widget::toggler(on).on_toggle(set_light(light, change)),
            )
        };
        let look = group(
            "Look",
            vec![
                slide("Brightness", 0.0..=1.0, light.brightness, |l, v| {
                    l.brightness = v
                }),
                slide("Length", Light::LENGTH, light.length, |l, v| l.length = v),
                hint(
                    slide("Softness", 0.0..=1.0, light.softness, |l, v| l.softness = v),
                    "0 % ends the glint with a hard edge",
                ),
            ],
        );
        let reflection = group(
            "Reflection",
            vec![
                slide("Strength", 0.0..=1.0, light.reflection, |l, v| {
                    l.reflection = v
                }),
                hint(
                    slide("Length", Light::LENGTH, light.reflection_length, |l, v| {
                        l.reflection_length = v
                    }),
                    "How long the reflection is, compared to the glint",
                ),
                option(
                    "Color",
                    own_color(
                        Of::Reflection,
                        light.reflection_color.is_some(),
                        "Like the light",
                    ),
                ),
            ],
        );
        let distance = group(
            "Distance",
            vec![
                hint(
                    slide("Range", Light::RANGE, light.range, |l, v| l.range = v),
                    "How far the light reaches, 100 % is the height of the screen",
                ),
                hint(
                    slide("Falloff", Light::FALLOFF, light.falloff, |l, v| {
                        l.falloff = v
                    }),
                    "How much darker it gets with distance, 100 % is like real light",
                ),
            ],
        );
        let place = group(
            "Place",
            vec![
                slide("Light X", 0.0..=1.0, light.place[0], |l, v| l.place[0] = v),
                slide("Light Y", 0.0..=1.0, light.place[1], |l, v| l.place[1] = v),
            ],
        );
        let shines_on = beside(
            vec![
                widget::text::heading("Shines on").width(LABEL).into(),
                toggle("Windows", light.windows, |l, on| l.windows = on),
                toggle("Popups", light.popups, |l, on| l.popups = on),
                toggle("Bar", light.bar, |l, on| l.bar = on),
            ],
            wide,
        );

        let bar_outline = widget::row::with_capacity(2)
            .push(own_color(
                Of::BarOutline,
                glint.bar_outline_color.is_some(),
                "Like windows",
            ))
            .push(
                widget::toggler(glint.bar_outline)
                    .on_toggle(set(glint, |g, on| g.bar_outline = on)),
            )
            .align_y(Alignment::Center)
            .spacing(space.space_xs);
        let bar = beside(
            vec![
                option("Bar outline", bar_outline),
                hint(
                    slider(
                        "Fade",
                        0.0..=1.0,
                        glint.bar_outline_fade,
                        set(glint, |g, v| g.bar_outline_fade = v),
                    ),
                    "0 % closes the bar's outline, 100 % leaves only its upper edge",
                ),
            ],
            wide,
        );

        let mut animation = widget::row::with_capacity(Animation::ALL.len() + 2)
            .align_y(Alignment::Center)
            .spacing(space.space_xxxs);
        if wide {
            animation = animation.push(widget::text::body("Animation").width(LABEL));
        }
        for each in Animation::ALL {
            let name = widget::text::body(format!("{each:?}"));
            let animated = Light {
                animation: each,
                ..light
            };
            animation = animation.push(
                choice(name, each == light.animation)
                    .padding([4, 6]) // or the speed doesn't fit next to them
                    .on_press(Message::Light(animated)),
            );
        }
        let speed = (light.animation != Animation::Off).then(|| {
            // the buttons leave no space for a label as wide as the others
            let width = if wide { Length::Shrink } else { LABEL };
            let change = set_light(light, |l, v| l.speed = v);
            labeled_slider("Speed", width, Light::SPEED, light.speed, change)
        });
        let animation = if wide {
            let speed =
                speed.map(|speed| widget::container(speed).padding([0, 0, 0, space.space_xs]));
            animation.push_maybe(speed).into()
        } else {
            let mut lines = vec![widget::text::body("Animation").into(), animation.into()];
            lines.extend(speed);
            rows(lines)
        };

        let selected_light = rows(vec![
            lights.into(),
            color,
            animation,
            beside(vec![look, reflection], wide),
            beside(vec![distance, place], wide),
            shines_on,
        ]);
        rows(vec![card(everything), card(selected_light), card(bar)])
    }
}

/// Next to each other, or below each other in a narrow window
fn beside(items: Vec<Element<'_, Message>>, wide: bool) -> Element<'_, Message> {
    if wide {
        widget::row::with_children(items)
            .align_y(Alignment::Center)
            .spacing(cosmic::theme::spacing().space_m)
            .into()
    } else {
        rows(items)
    }
}

fn rows(items: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    widget::column::with_children(items)
        .spacing(cosmic::theme::spacing().space_xxs)
        .into()
}

/// Closer together than [`rows`], so it's easy to see what belongs together
fn group<'a>(name: &'static str, mut options: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    options.insert(0, widget::text::heading(name).into());
    widget::column::with_children(options)
        .spacing(cosmic::theme::spacing().space_xxxs)
        .width(Length::Fill)
        .into()
}

/// Around options that belong to the same thing
fn card(options: Element<'_, Message>) -> Element<'_, Message> {
    let space = cosmic::theme::spacing();
    widget::container(options)
        .class(cosmic::theme::Container::List)
        .padding([space.space_xxs, space.space_s])
        .width(Length::Fill)
        .into()
}

/// A message with these settings and one change
fn set<T>(glint: &GlintConfig, change: fn(&mut GlintConfig, T)) -> impl Fn(T) -> Message + 'static
where
    T: 'static,
{
    let glint = glint.clone();
    move |value| {
        let mut glint = glint.clone();
        change(&mut glint, value);
        Message::Set(glint)
    }
}

fn set_light<T: 'static>(
    light: Light,
    change: fn(&mut Light, T),
) -> impl Fn(T) -> Message + 'static {
    move |value| {
        let mut light = light;
        change(&mut light, value);
        Message::Light(light)
    }
}

fn hint<'a>(what: impl Into<Element<'a, Message>>, text: &'static str) -> Element<'a, Message> {
    let text = widget::text::body(text);
    widget::tooltip(what, text, widget::tooltip::Position::Top).into()
}

fn option<'a>(
    label: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    widget::row::with_capacity(2)
        .push(widget::text::body(label).width(Length::Fill))
        .push(control)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn slider<'a>(
    label: &'static str,
    range: RangeInclusive<f32>,
    value: f32,
    change: impl Fn(f32) -> Message + 'static,
) -> Element<'a, Message> {
    labeled_slider(label, LABEL, range, value, change)
}

fn labeled_slider<'a>(
    label: &'static str,
    label_width: Length,
    range: RangeInclusive<f32>,
    value: f32,
    change: impl Fn(f32) -> Message + 'static,
) -> Element<'a, Message> {
    widget::row::with_capacity(3)
        .push(widget::text::body(label).width(label_width))
        .push(widget::slider(range, value, change).step(0.01))
        .push(
            widget::text::body(format!("{:.0} %", value * 100.0))
                .align_x(Alignment::End)
                .width(Length::Fixed(48.0)),
        )
        .align_y(Alignment::Center)
        .spacing(cosmic::theme::spacing().space_xxs)
        .width(Length::Fill)
        .into()
}

/// A dot in the light's color, and its number
fn light_button<'a>(index: usize, color: [f32; 3], selected: bool) -> Element<'a, Message> {
    let dot = widget::container(widget::Space::new())
        .width(Length::Fixed(12.0))
        .height(Length::Fixed(12.0))
        .style(move |theme: &cosmic::Theme| widget::container::Style {
            background: Some(Color::from(color).into()),
            border: Border {
                color: theme.cosmic().palette.neutral_8.into(),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        });
    let content = widget::row::with_capacity(2)
        .push(dot)
        .push(widget::text::body((index + 1).to_string()))
        .align_y(Alignment::Center)
        .spacing(6);
    choice(content, selected)
        .name(format!("Light {}", index + 1))
        .on_press(Message::Select(index))
        .into()
}

/// One of several buttons, of which one is selected
fn choice<'a>(
    content: impl Into<Element<'a, Message>>,
    selected: bool,
) -> widget::Button<'a, Message> {
    widget::button::custom(content)
        .class(if selected {
            cosmic::theme::Button::Suggested
        } else {
            cosmic::theme::Button::Standard
        })
        .padding([4, 10])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_is_recognized_after_an_update() {
        for (exe, glint) in [
            ("/home/me/.local/share/holyglint/cosmic-comp", true),
            (
                "/home/me/.local/share/holyglint/cosmic-comp (deleted)",
                true,
            ),
            ("/usr/bin/cosmic-comp", false),
            ("/usr/bin/cosmic-comp (deleted)", false),
            ("/home/me/.local/share/holyglint/holyglint", false),
        ] {
            assert_eq!(draws_glint(Path::new(exe)), glint, "{exe}");
        }
    }

    #[test]
    fn two_windows_keep_each_others_changes() {
        let folder = std::env::temp_dir().join(format!("holyglint-two-{}", std::process::id()));
        let window = || Page {
            config: cosmic_config::Config::with_custom_path("test", 1, folder.clone()).ok(),
            glint: GlintConfig::default(),
            ..Page::new("").0
        };
        let (mut one, mut two) = (window(), window());
        let _ = one.update(Message::Light(Light {
            brightness: 0.25,
            ..one.light()
        }));
        let _ = one.update(Message::Save);
        let _ = two.update(Message::Changed);
        let _ = two.update(Message::Light(Light {
            color: [1.0, 0.0, 0.0],
            ..two.light()
        }));
        let _ = two.update(Message::Changed);
        assert_eq!(
            two.light().color,
            [1.0, 0.0, 0.0],
            "what is not saved yet stays"
        );
        let _ = two.update(Message::Save);
        let _ = one.update(Message::Changed);
        assert_eq!(
            (one.light().brightness, one.light().color),
            (0.25, [1.0, 0.0, 0.0])
        );
        assert_eq!(one.glint, two.glint);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_can_have_settings_of_its_own() {
        let folder = std::env::temp_dir().join(format!("holyglint-own-{}", std::process::id()));
        let own = cosmic_config::Config::with_custom_path("own", 1, folder.clone()).unwrap();
        let mine = GlintConfig {
            bar_outline: true,
            ..Default::default()
        };
        own.set("glint", &mine).unwrap();
        let mut page = Page::own("", own.clone(), None);
        assert_eq!(page.glint, mine);
        let _ = page.update(Message::Light(Light {
            brightness: 0.25,
            ..page.light()
        }));
        page.close();
        let saved = own.get::<GlintConfig>("glint").unwrap();
        assert!(saved.bar_outline);
        assert_eq!(saved.lights[0].brightness, 0.25);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn reset_can_be_undone_until_the_next_change() {
        let mine = GlintConfig {
            enabled: false,
            bar_outline: true,
            lights: vec![
                Light::default(),
                Light {
                    brightness: 0.25,
                    place: [0.1, 0.9],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let folder = std::env::temp_dir().join(format!("holyglint-reset-{}", std::process::id()));
        let mut page = Page {
            config: cosmic_config::Config::with_custom_path("test", 1, folder.clone()).ok(),
            glint: mine.clone(),
            selected: 1,
            ..Page::new("").0
        };
        let _ = page.update(Message::Reset);
        let normal = GlintConfig {
            enabled: false,
            ..Default::default()
        };
        assert_eq!(page.glint, normal, "it stays switched off");

        let _ = page.update(Message::Save);
        let _ = page.update(Message::Changed);
        assert_eq!(
            page.before_reset.as_ref(),
            Some(&mine),
            "saving it is no new change"
        );
        let _ = page.update(Message::Set(mine.clone()));
        assert_eq!((&page.glint, &page.before_reset), (&mine, &None));

        let _ = page.update(Message::Reset);
        let _ = page.update(Message::Light(Light {
            length: 2.0,
            ..page.light()
        }));
        assert_eq!(page.before_reset, None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn options_belong_to_the_selected_light() {
        let mut page = Page {
            config: None,
            glint: GlintConfig::default(),
            ..Page::new("").0
        };
        let red = [1.0, 0.0, 0.0];
        let _ = page.update(Message::AddLight);
        let _ = page.update(Message::Light(Light {
            color: red,
            ..page.light()
        }));
        let colors =
            |page: &Page| -> Vec<_> { page.glint.lights.iter().map(|l| l.color).collect() };
        assert_eq!((page.selected, colors(&page)), (1, vec![[1.0; 3], red]));

        let _ = page.update(Message::Select(0));
        let _ = page.update(Message::Color(
            Of::Light,
            color::Change::Typed(1, "0".into()),
        ));
        assert_eq!(
            colors(&page),
            [[1.0, 0.0, 1.0], red],
            "the picker follows the selection"
        );
        let _ = page.update(Message::Move(1, [0.25, 0.5]));
        assert_eq!(
            (page.selected, page.glint.lights[1].place),
            (0, [0.25, 0.5])
        );

        // the reflection has the color of the light until it gets its own
        assert_eq!(page.color(Of::Reflection), [1.0, 0.0, 1.0]);
        let _ = page.update(Message::Color(
            Of::Reflection,
            color::Change::Typed(2, "0".into()),
        ));
        assert_eq!(
            (page.color(Of::Light), page.color(Of::Reflection)),
            ([1.0, 0.0, 1.0], red)
        );
        assert_eq!(page.glint.lights[1].reflection_color, None);
        let _ = page.update(Message::Paint(Of::Reflection, None));
        assert_eq!(page.color(Of::Reflection), [1.0, 0.0, 1.0]);

        let _ = page.update(Message::Select(1));
        let _ = page.update(Message::RemoveLight);
        assert_eq!((page.selected, colors(&page)), (0, vec![[1.0, 0.0, 1.0]]));
    }
}
