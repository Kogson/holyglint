// SPDX-License-Identifier: GPL-3.0-only

//! A little copy of the desktop with windows, a popup and the bar. Dragging the dot moves the light,
//! and the windows can be moved, resized, closed and added too.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use cosmic::{
    Element, Renderer, Theme,
    iced::core::{
        alignment::Vertical,
        image::Id,
        text::{self, Paragraph},
    },
    iced::{
        Color, Event, Length, Point, Rectangle, Size, Vector, mouse,
        widget::canvas::{self, Action, Canvas, Frame, Geometry, LineCap, Path, Stroke},
        window,
    },
    widget::image::Handle,
};
use cosmic_comp_config::glint::{GlintConfig, Light, Look, Phases};

use crate::{
    Message,
    picture::Picture,
    wallpaper,
    windows::{Change, Edges, Window},
};

/// Size of the pretend screen
const SCREEN: Size = Size::new(1600.0, 900.0);
const BAR: Rectangle = Rectangle {
    x: 20.0,
    y: 806.0,
    width: 1560.0,
    height: 84.0,
};
/// Space around it, so the dot stays visible at the edges
const MARGIN: f32 = 12.0;
/// How close to a center line the dot jumps onto it, in pixels
const SNAP: f32 = 8.0;
/// Between two pictures of an animated light. The preview is drawn on the processor, so not as many as on the desktop.
const FRAME: Duration = Duration::from_millis(33);
const ADD: &str = "click me!";
/// How far from the middle of the dot or a button a click still counts, in pixels
const TOUCH: f32 = 10.0;
/// The same for the edges of a window
const EDGE: f32 = 5.0;

pub fn view<'a>(
    glint: &'a GlintConfig,
    selected: usize,
    center_lines: bool,
    windows: &'a [Window],
    can_drag: bool,
    wallpaper: Option<Handle>,
) -> Element<'a, Message> {
    // Canvases draw pictures on top of everything else, so the wallpaper needs its own one below.
    cosmic::iced::widget::stack![
        Canvas::new(Backdrop(wallpaper))
            .width(Length::Fill)
            .height(Length::Fill),
        Canvas::new(Preview {
            glint,
            selected,
            center_lines,
            windows,
            can_drag,
        })
        .width(Length::Fill)
        .height(Length::Fill),
    ]
    .into()
}

struct Backdrop(Option<Handle>);

/// The wallpaper with exactly the pixels it has on the screen. Otherwise iced scales it again for every frame,
/// which makes everything lag in a big window.
#[derive(Default)]
struct Fitted {
    screen_scale: Option<f32>,
    copy: RefCell<Option<(Id, [u32; 2], Handle)>>,
}

impl canvas::Program<Message, Theme, Renderer> for Backdrop {
    type State = Fitted;

    fn update(
        &self,
        fitted: &mut Fitted,
        event: &Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let Event::Window(window::Event::Rescaled(scale)) = event else {
            return None;
        };
        fitted.screen_scale = Some(*scale);
        Some(Action::request_redraw())
    }

    fn draw(
        &self,
        fitted: &Fitted,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let area = screen(bounds);
        let Some(picture) = &self.0 else {
            let dark = Color::from(theme.cosmic().palette.neutral_0);
            frame.fill_rectangle(area.position(), area.size(), dark);
            return vec![frame.into_geometry()];
        };
        let scale = fitted.screen_scale.unwrap_or(1.0);
        let pixels = [area.width, area.height].map(|side| (side * scale).round().max(1.0) as u32);
        let mut copy = fitted.copy.borrow_mut();
        if !matches!(&*copy, Some((id, size, _)) if *id == picture.id() && *size == pixels) {
            *copy = wallpaper::resized(picture, pixels).map(|new| (picture.id(), pixels, new));
        }
        if let Some((_, _, copy)) = &*copy {
            let [width, height] = pixels.map(|side| side as f32 / scale);
            frame.draw_image(
                Rectangle::new(area.position(), Size::new(width, height)),
                copy,
            );
        }
        vec![frame.into_geometry()]
    }
}

struct Preview<'a> {
    glint: &'a GlintConfig,
    /// The light that the options belong to
    selected: usize,
    center_lines: bool,
    windows: &'a [Window],
    can_drag: bool,
}

/// The pretend screen inside the widget: as large as fits, in the middle, on whole pixels
fn screen(widget: Rectangle) -> Rectangle {
    let scale = ((widget.width - 2.0 * MARGIN) / SCREEN.width)
        .min((widget.height - 2.0 * MARGIN) / SCREEN.height)
        .max(0.01);
    let size = SCREEN * scale;
    let middle = |start: f32, space: f32| (start + space / 2.0).round() - start;
    Rectangle::new(
        Point::new(
            middle(widget.x, widget.width - size.width),
            middle(widget.y, widget.height - size.height),
        ),
        size,
    )
}

/// Something from the pretend screen inside the widget. On whole pixels, or the overlapping pieces of the
/// straight lines would show as dots.
fn shown(screen: Rectangle, shape: Rectangle) -> Rectangle {
    let scale = screen.width / SCREEN.width;
    Rectangle {
        x: screen.x + (shape.x * scale).round(),
        y: screen.y + (shape.y * scale).round(),
        width: (shape.width * scale).round(),
        height: (shape.height * scale).round(),
    }
}

fn close_button(window: Rectangle) -> Point {
    Point::new(window.x + window.width - 12.0, window.y + 12.0)
}

/// The + and the words next to it, on one button in the middle of the bar
struct AddButton {
    area: Rectangle,
    plus: Point,
    arm: f32,
    words: Point,
    text_size: f32,
}

fn add_button(screen: Rectangle) -> AddButton {
    let bar = shown(screen, BAR);
    // leaves some of the bar around it, but can still be read in a small window
    let height = (bar.height * 0.76).round().max(12.0);
    let text_size = height * 0.75;
    let (arm, gap, end) = (height * 0.22, height * 0.35, height * 0.6);
    let words = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content: ADD,
        bounds: Size::INFINITE,
        size: text_size.into(),
        line_height: text::LineHeight::default(),
        font: cosmic::font::bold(),
        align_x: text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: text::Shaping::default(),
        wrapping: text::Wrapping::None,
        ellipsize: text::Ellipsize::None,
    });
    let width = end + 2.0 * arm + gap + words.min_width() + end;
    let middle = bar.center();
    let left = middle.x - width / 2.0;
    AddButton {
        area: Rectangle::new(
            Point::new(left, middle.y - height / 2.0),
            Size::new(width, height),
        ),
        plus: Point::new(left + end + arm, middle.y),
        arm,
        words: Point::new(left + end + 2.0 * arm + gap, middle.y),
        text_size,
    }
}

fn dot(screen: Rectangle, place: [f32; 2]) -> Point {
    Point::new(
        screen.x + place[0] * screen.width,
        screen.y + place[1] * screen.height,
    )
}

fn place_at(screen: Rectangle, cursor: Point) -> [f32; 2] {
    [
        ((cursor.x - screen.x) / screen.width).clamp(0.0, 1.0),
        ((cursor.y - screen.y) / screen.height).clamp(0.0, 1.0),
    ]
}

/// Each direction on its own, so the light can also stay in the middle of just one
fn snap(screen: Rectangle, place: [f32; 2]) -> [f32; 2] {
    let near = |place: f32, length: f32| {
        if ((place - 0.5) * length).abs() <= SNAP {
            0.5
        } else {
            place
        }
    };
    [near(place[0], screen.width), near(place[1], screen.height)]
}

/// 1 up to `start`, 0 from `end` on. This, the two below and [`Light::arrives`] do the same as cosmic-comp's rounded_outline.frag.
fn fade(value: f32, start: f32, end: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

fn glow(at: Point, middle: Point, reach: f32, softness: f32) -> f32 {
    let start = 0.98 + (0.1 - 0.98) * softness;
    fade(at.distance(middle) / reach, start, 1.0)
}

/// How far it is from the second point to the first along an outline of this size, the shorter way around and
/// negative if that is to the left. They are measured from its middle.
fn way_between(size: Size, a: Vector, b: Vector) -> f32 {
    let half_way = size.width + size.height;
    let along = |from_middle: Vector| {
        let (x, y) = (
            from_middle.x + size.width / 2.0,
            from_middle.y + size.height / 2.0,
        );
        if x * size.height > y * size.width {
            x + y
        } else {
            2.0 * half_way - x - y
        }
    };
    let way = along(a) - along(b);
    way - 2.0 * half_way * (way / (2.0 * half_way)).round()
}

/// Where this point would be if the outline had sharp corners, measured from its middle
fn sharp(shape: Rectangle, radius: f32, at: Point) -> Vector {
    let from_middle = at - shape.center();
    let limit = |value: f32, side: f32| {
        let inner = (side / 2.0 - radius).max(0.0);
        value.clamp(-inner, inner)
    };
    let inner = Vector::new(
        limit(from_middle.x, shape.width),
        limit(from_middle.y, shape.height),
    );
    let away = from_middle - inner;
    inner + away * (radius / away.x.abs().max(away.y.abs()).max(0.001))
}

fn rainbow(hue: f32) -> [f32; 3] {
    [0.0, 2.0, 1.0].map(|third| {
        let place = (hue + third / 3.0).rem_euclid(1.0);
        ((place * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0)
    })
}

/// The color of the active window's outline, chosen like cosmic-comp does
pub fn outline_color(theme: &Theme) -> Color {
    let cosmic = theme.cosmic();
    Color::from(cosmic.window_hint.map_or(cosmic.accent_color(), Into::into))
}

/// The color of the glint at this point of an outline, and how much of the line below it covers.
/// Where lights meet it gets brighter, and their colors mix.
fn shine(looks: &[Look], shape: Rectangle, radius: f32, at: Point) -> ([f32; 3], f32) {
    let (mut colors, mut sum, mut dark) = ([0.0; 3], 0.0, 1.0);
    for Look { light, streak, hue } in looks {
        let from_corner = [
            light.place[0] * SCREEN.width - shape.x,
            light.place[1] * SCREEN.height - shape.y,
        ];
        let ([x, y], reach) = light.spot([shape.width, shape.height], from_corner);
        let spot = Point::new(shape.x + x, shape.y + y);
        let opposite = Point::new(shape.x + shape.width - x, shape.y + shape.height - y);
        let lamp = Point::new(
            light.place[0] * SCREEN.width,
            light.place[1] * SCREEN.height,
        );
        let back = reach * light.reflection_length;
        let mut facing = glow(at, spot, reach, light.softness);
        let mut opposite = light.reflection * glow(at, opposite, back, light.softness);
        let mut color = light.color;
        let mut reflection = light.reflection_color.unwrap_or(color);
        if streak.is_some() || hue.is_some() {
            let way = way_between(
                shape.size(),
                sharp(shape, radius, at),
                spot - shape.center(),
            );
            if let Some(middle) = streak {
                let way_back = way - way.signum() * (shape.width + shape.height);
                for (light, color, at) in [
                    (&mut facing, &mut color, way / reach),
                    (&mut opposite, &mut reflection, way_back / back),
                ] {
                    let streak = fade((at - middle).abs(), 0.0, 0.4);
                    *light *= 0.55 + 1.45 * streak;
                    *color = color.map(|c| c + (1.0 - c) * 0.5 * streak.powi(3));
                }
            }
            if let Some(hue) = hue {
                color = rainbow(way.abs() / reach - hue);
                reflection = light.reflection_color.unwrap_or(color);
            }
        }
        let shine = light.brightness
            * light.arrives(at.distance(lamp) / SCREEN.height)
            * facing.max(opposite);
        let shine = shine.min(1.0);
        if shine > 0.0 {
            for (channel, sum) in colors.iter_mut().enumerate() {
                let mixed = color[channel] * facing + reflection[channel] * opposite;
                *sum += shine * mixed / (facing + opposite);
            }
        }
        sum += shine;
        dark *= 1.0 - shine;
    }
    if sum > 0.0 {
        // rounding can end a tiny bit above 1, and iced crashes with such a color
        (colors.map(|color| (color / sum).min(1.0)), 1.0 - dark)
    } else {
        (colors, 0.0)
    }
}

/// Points around a rounded rectangle, close enough together to color each piece on its own
fn outline(area: Rectangle, radius: f32) -> Vec<Point> {
    let mut points = Vec::new();
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let corners = [
        (right - radius, area.y + radius, -90.0_f32),
        (right - radius, bottom - radius, 0.0),
        (area.x + radius, bottom - radius, 90.0),
        (area.x + radius, area.y + radius, 180.0),
    ];
    for (x, y, start) in corners {
        for step in 0..=6 {
            let angle = (start + step as f32 * 15.0).to_radians();
            let next = Point::new(x + radius * angle.cos(), y + radius * angle.sin());
            extend_to(&mut points, next);
        }
    }
    let first = points[0];
    extend_to(&mut points, first);
    points
}

fn extend_to(points: &mut Vec<Point>, next: Point) {
    if let Some(&last) = points.last() {
        let pieces = (last.distance(next) / 6.0).ceil().max(1.0);
        for piece in 1..pieces as usize {
            points.push(last + (next - last) * (piece as f32 / pieces));
        }
    }
    points.push(next);
}

/// Two lines through `at`, one of them ends at `arm` from there
fn cross(frame: &mut Frame, at: Point, arm: Vector, color: Color) {
    for arm in [arm, Vector::new(-arm.y, arm.x)] {
        let stroke = Stroke::default().with_color(color).with_width(1.5);
        frame.stroke(&Path::line(at - arm, at + arm), stroke);
    }
}

/// What the mouse can do something with
#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    Light(usize),
    Add,
    Close(u32),
    Window(Window, Edges),
}

/// What is being dragged, and what it was like when that started. The preview itself can be a few messages behind.
enum Drag {
    /// Which one, and from the mouse to the middle of its dot
    Light(usize, Vector),
    Window(Window, Edges, Point),
}

impl Preview<'_> {
    /// From below to the top, where the selected one is
    fn lights(&self) -> impl DoubleEndedIterator<Item = usize> {
        let others = (0..self.glint.lights.len()).filter(|&light| light != self.selected);
        others.chain([self.selected])
    }

    fn target(&self, screen: Rectangle, at: Point) -> Option<Target> {
        let touched = |&index: &usize| {
            let place = self.glint.lights[index].place;
            at.distance(dot(screen, place)) <= TOUCH
        };
        if let Some(light) = self.lights().rev().find(touched) {
            return Some(Target::Light(light));
        }
        if add_button(screen).area.expand(4.0).contains(at) {
            return Some(Target::Add);
        }
        self.windows.iter().rev().find_map(|&window| {
            let area = shown(screen, window.area);
            if !area.expand(EDGE).contains(at) {
                None
            } else if at.distance(close_button(area)) <= TOUCH - 2.0 {
                Some(Target::Close(window.id))
            } else {
                Some(Target::Window(window, Edges::near(at, area, EDGE)))
            }
        })
    }

    fn under(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Target> {
        let at = cursor.position_in(bounds).filter(|_| self.can_drag)?;
        self.target(screen(bounds), at)
    }

    fn paint(&self, frame: &mut Frame, colors: Colors, bounds: Rectangle, looks: &[Look]) {
        let glint = self.glint;
        let Colors { line, text, .. } = colors;
        let area = screen(bounds);
        let scale = area.width / SCREEN.width;

        let round = |area: Rectangle, radius: f32| {
            Path::rounded_rectangle(area.position(), area.size(), radius.into())
        };
        let windows = self.windows.iter().map(|window| {
            let shines: fn(&Light) -> bool = if window.popup {
                |light| light.popups
            } else {
                |light| light.windows
            };
            (shines, line, 0.0, true, window.area, 24.0)
        });
        let bar_shines: fn(&Light) -> bool = |light| light.bar;
        let (bar_line, bar_fade) = if glint.bar_outline {
            let color = glint.bar_outline_color.map_or(line, Color::from);
            (color, glint.bar_outline_fade)
        } else {
            (line, 0.0)
        };
        let bar = (bar_shines, bar_line, bar_fade, false, BAR, BAR.height / 2.0);
        for (shines, line, fade_below, closeable, shape, radius) in windows.chain([bar]) {
            let on_screen = shown(area, shape);
            frame.fill(&round(on_screen, radius * scale), colors.window);

            let mut lights = looks.to_vec();
            lights.retain(|look| glint.enabled && shines(&look.light));
            for piece in outline(on_screen, radius * scale).windows(2) {
                let at = Point::new((piece[0].x - area.x) / scale, (piece[0].y - area.y) / scale);
                let (glint, cover) = shine(&lights, shape, radius, at);
                let mix = |from: f32, to: f32| from + (to - from) * cover;
                let down = (at.y - shape.y) / shape.height;
                let alpha = fade(down, 1.0 - fade_below, 1.4 - fade_below);
                let color = Color::from_rgba(
                    mix(line.r, glint[0]),
                    mix(line.g, glint[1]),
                    mix(line.b, glint[2]),
                    alpha,
                );
                frame.stroke(
                    &Path::line(piece[0], piece[1]),
                    Stroke::default()
                        .with_color(color)
                        .with_width(2.0)
                        .with_line_cap(LineCap::Square),
                );
            }
            if closeable {
                let at = close_button(on_screen);
                cross(frame, at, Vector::new(3.0, 3.0), text);
            }
        }

        let add = add_button(area);
        frame.fill(&round(add.area, add.area.height / 2.0), colors.add);
        cross(frame, add.plus, Vector::new(add.arm, 0.0), colors.on_add);
        frame.fill_text(canvas::Text {
            content: ADD.into(),
            position: add.words,
            color: colors.on_add,
            size: add.text_size.into(),
            font: cosmic::font::bold(),
            align_y: Vertical::Center,
            ..Default::default()
        });

        if self.center_lines {
            // in the middle of a pixel, so the thin line is sharp
            let middle = Point::new(
                area.x + (area.width / 2.0).floor() + 0.5,
                area.y + (area.height / 2.0).floor() + 0.5,
            );
            let (right, bottom) = (area.x + area.width, area.y + area.height);
            // dark below light, to be seen on any wallpaper
            for (width, color) in [(3.0, Color::BLACK), (1.0, Color::WHITE)] {
                let stroke = Stroke::default()
                    .with_color(Color { a: 0.6, ..color })
                    .with_width(width);
                for (from, to) in [
                    (Point::new(middle.x, area.y), Point::new(middle.x, bottom)),
                    (Point::new(area.x, middle.y), Point::new(right, middle.y)),
                ] {
                    frame.stroke(&Path::line(from, to), stroke);
                }
            }
        }

        for index in self.lights() {
            let dot = dot(area, glint.lights[index].place);
            let color = Color::from(glint.lights[index].color);
            for (radius, alpha) in [(11.0, 0.15), (8.0, 0.3), (5.0, 1.0)] {
                frame.fill(&Path::circle(dot, radius), Color { a: alpha, ..color });
            }
            frame.stroke(
                &Path::circle(dot, 5.0),
                Stroke::default().with_color(line).with_width(1.0),
            );
            if index == self.selected && glint.lights.len() > 1 {
                // dark below light, to be seen on any wallpaper
                for (width, color) in [(4.0, Color::BLACK), (2.0, Color::WHITE)] {
                    let stroke = Stroke::default().with_color(color).with_width(width);
                    frame.stroke(&Path::circle(dot, 9.0), stroke);
                }
            }
        }
    }
}

/// The desktop's own ones
#[derive(Clone, Copy, PartialEq)]
struct Colors {
    line: Color,
    window: Color,
    text: Color,
    /// The button that adds a window, and what is on it
    add: Color,
    on_add: Color,
}

#[derive(Default)]
struct State {
    drag: Option<Drag>,
    phases: Phases,
    /// When the phases were changed, while a light is animated
    moved: Option<Instant>,
    picture: Picture<(
        Rectangle,
        Colors,
        GlintConfig,
        usize,
        bool,
        Vec<Window>,
        Vec<Look>,
    )>,
}

impl canvas::Program<Message, Theme, Renderer> for Preview<'_> {
    type State = State;

    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if !self.glint.animated() {
                state.moved = None;
                return None;
            }
            let moved = state.moved.get_or_insert(*now);
            let passed = now.duration_since(*moved);
            // the window is drawn for the mouse too, and more often
            // rounding can wake it a tiny bit too early
            if passed + Duration::from_millis(1) >= FRAME {
                self.glint.advance(&mut state.phases, passed.as_secs_f32());
                *moved = *now;
            }
            let rest = self.glint.rest(&state.phases, FRAME.as_secs_f32());
            return Some(Action::request_redraw_at(
                *moved + Duration::from_secs_f32(rest),
            ));
        }
        if let Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event {
            state.drag = None;
            return None;
        }
        let screen = screen(bounds);
        let at = cursor.position()?;
        let at = Point::new(at.x - bounds.x, at.y - bounds.y);
        let message = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if self.can_drag && cursor.is_over(bounds) =>
            {
                match self.target(screen, at)? {
                    Target::Light(light) => {
                        let place = self.glint.lights[light].place;
                        state.drag = Some(Drag::Light(light, dot(screen, place) - at));
                        Message::Select(light)
                    }
                    Target::Add => Message::Windows(Change::Add),
                    Target::Close(id) => Message::Windows(Change::Close(id)),
                    Target::Window(window, edges) => {
                        state.drag = Some(Drag::Window(window, edges, at));
                        Message::Windows(Change::Place(window.id, window.area))
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => match state.drag.as_ref()? {
                Drag::Light(light, to_dot) => {
                    let mut place = place_at(screen, at + *to_dot);
                    if self.center_lines {
                        place = snap(screen, place);
                    }
                    Message::Move(*light, place)
                }
                Drag::Window(window, edges, from) => {
                    let by = (at - *from) * (SCREEN.width / screen.width);
                    Message::Windows(Change::Place(window.id, edges.drag(window.area, by)))
                }
            },
            _ => return None,
        };
        Some(Action::publish(message).and_capture())
    }

    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let background = theme.cosmic().background(false);
        let button = &theme.cosmic().accent_button;
        let points_at_add = state.drag.is_none() && self.under(bounds, cursor) == Some(Target::Add);
        let colors = Colors {
            line: outline_color(theme),
            window: background.base.into(),
            text: theme.cosmic().on_bg_color().into(),
            add: if points_at_add {
                button.hover.into()
            } else {
                button.base.into()
            },
            on_add: button.on.into(),
        };
        let looks = self.glint.looks(&state.phases);
        let shows = (
            bounds,
            colors,
            self.glint.clone(),
            self.selected,
            self.center_lines,
            self.windows.to_vec(),
            looks.clone(),
        );
        let paint = |frame: &mut Frame| self.paint(frame, colors, bounds, &looks);
        state.picture.draw(renderer, bounds.size(), shows, paint)
    }

    fn mouse_interaction(
        &self,
        state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match (&state.drag, self.under(bounds, cursor)) {
            (Some(Drag::Window(_, edges, _)), _) if *edges != Edges::default() => edges.cursor(),
            (Some(_), _) => mouse::Interaction::Grabbing,
            (None, Some(Target::Light(_))) => mouse::Interaction::Grab,
            (None, Some(Target::Add | Target::Close(_))) => mouse::Interaction::Pointer,
            (None, Some(Target::Window(_, edges))) => edges.cursor(),
            (None, None) => mouse::Interaction::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use cosmic_comp_config::glint::Animation;

    use super::*;

    fn shine(lights: &[Light], shape: Rectangle, at: Point) -> ([f32; 3], f32) {
        let looks: Vec<_> = lights.iter().map(|light| light.look(0.0)).collect();
        super::shine(&looks, shape, 0.0, at)
    }

    #[test]
    fn the_way_around_has_no_jumps() {
        let window = Rectangle::new(Point::new(180.0, 130.0), Size::new(760.0, 500.0));
        for (shape, radius) in [(window, 24.0), (BAR, BAR.height / 2.0), (window, 0.0)] {
            let half_way = shape.width + shape.height;
            for spot in [[0.5, 0.0], [0.0, 0.0], [1.0, 0.3]] {
                let spot = Point::new(
                    shape.x + spot[0] * shape.width,
                    shape.y + spot[1] * shape.height,
                );
                let way = |at| {
                    let from = spot - shape.center();
                    way_between(shape.size(), sharp(shape, radius, at), from).abs()
                };
                let ways: Vec<_> = outline(shape, radius).into_iter().map(way).collect();
                // the points are up to 6.1 apart, and up to twice as far on a stretched corner
                let jump = ways.windows(2).map(|w| (w[0] - w[1]).abs());
                assert!(jump.fold(0.0, f32::max) < 13.0, "{shape:?} {spot:?}");
                let farthest = ways.into_iter().fold(0.0, f32::max);
                assert!(farthest <= half_way && farthest > half_way - 13.0);
            }
        }
    }

    #[test]
    fn streak_stays_in_the_glint() {
        let shape = Rectangle::new(Point::new(400.0, 300.0), Size::new(800.0, 300.0));
        let light = Light {
            animation: Animation::Shine,
            falloff: 0.0,
            length: 0.5,
            ..Default::default()
        };
        let cover = |x: f32, y: f32, phase| {
            super::shine(&[light.look(phase)], shape, 0.0, Point::new(x, y)).1
        };
        // the glint and its reflection are in the middle of the upper and lower edge, and 165 long on each side
        assert!(cover(800.0, 300.0, 0.25) > 0.99 && cover(800.0, 300.0, 0.0) < 0.56);
        assert!(
            cover(740.0, 300.0, 0.18) > cover(860.0, 300.0, 0.18) + 0.2,
            "from the left"
        );
        assert!(
            cover(860.0, 300.0, 0.32) > cover(740.0, 300.0, 0.32) + 0.2,
            "to the right"
        );
        assert!(
            cover(800.0, 600.0, 0.25) > cover(800.0, 600.0, 0.0) + 0.2,
            "reflection"
        );
        for step in 0..100 {
            let phase = step as f32 / 100.0;
            for (x, y) in [
                (400.0, 450.0),
                (1200.0, 450.0),
                (600.0, 300.0),
                (1000.0, 600.0),
            ] {
                assert_eq!(cover(x, y, phase), 0.0, "{x} {y} {phase}");
            }
        }
    }

    #[test]
    fn rainbow_replaces_the_color_but_not_an_own_reflection() {
        let shape = Rectangle::new(Point::new(400.0, 300.0), Size::new(800.0, 300.0));
        let red = [1.0, 0.0, 0.0];
        let light = Light {
            animation: Animation::Rainbow,
            falloff: 0.0,
            reflection: 1.0,
            length: 0.5,
            ..Default::default()
        };
        let (top, bottom) = (Point::new(800.0, 300.0), Point::new(800.0, 600.0));
        assert_eq!(shine(&[light], shape, top).0, red);
        for hue in [0.0, 1.0, -1.0] {
            let [r, g, b] = rainbow(hue);
            assert!(r > 0.999 && g < 0.001 && b < 0.001, "{hue}");
        }
        let blue = [0.0, 0.0, 1.0];
        let own = Light {
            reflection_color: Some(blue),
            ..light
        };
        assert_eq!(shine(&[own], shape, bottom).0, blue);
        assert_ne!(shine(&[light], shape, bottom).0, blue);
    }

    #[test]
    fn dot_and_light_match() {
        for size in [Size::new(500.0, 260.0), Size::new(200.0, 260.0)] {
            let screen = screen(Rectangle::new(Point::new(24.3, 500.7), size));
            for light in [[0.5, 0.0], [0.0, 1.0], [0.25, 0.75]] {
                let [x, y] = place_at(screen, dot(screen, light));
                assert!((x - light[0]).abs() < 1e-4 && (y - light[1]).abs() < 1e-4);
            }
            // dragged far outside
            assert_eq!(place_at(screen, Point::new(-900.0, 9000.0)), [0.0, 1.0]);
        }
    }

    #[test]
    fn mouse_finds_what_is_on_top() {
        let window = |id, popup, x| Window {
            id,
            area: Rectangle::new(Point::new(x, 200.0), Size::new(600.0, 400.0)),
            popup,
        };
        // the right one covers a part of the left one
        let windows = [window(7, false, 200.0), window(8, true, 600.0)];
        let mut glint = GlintConfig::default();
        let preview = Preview {
            glint: &glint.clone(),
            selected: 0,
            center_lines: false,
            windows: &windows,
            can_drag: true,
        };
        // half the size of the pretend screen
        let screen = Rectangle::new(Point::new(10.0, 10.0), Size::new(800.0, 450.0));
        let at = |x: f32, y: f32| preview.target(screen, Point::new(10.0 + x, 10.0 + y));
        let holds = |target, id| match target {
            Some(Target::Window(window, edges)) if window.id == id => edges.cursor(),
            other => panic!("{other:?}"),
        };
        use mouse::Interaction::{Grab, ResizingDiagonallyUp, ResizingHorizontally};
        assert_eq!(at(405.0, 5.0), Some(Target::Light(0)));
        assert_eq!(at(700.0, 30.0), None, "the light stays where it is");
        // the + and the words are one button, in the middle of the bar
        assert_eq!(at(400.0, 422.0), Some(Target::Add));
        let button = add_button(screen).area;
        assert!((button.center_x() - 410.0).abs() < 0.01 && button.width > 40.0);
        // it stays on the bar, so the glint on the bar's outline can be seen
        let bar = shown(screen, BAR);
        assert!(bar.y + 2.0 < button.y && button.y + button.height < bar.y + bar.height - 2.0);
        assert_eq!(at(39.0, 422.0), None);
        assert_eq!(holds(at(200.0, 200.0), 7), Grab);
        assert_eq!(holds(at(98.0, 200.0), 7), ResizingHorizontally);
        assert_eq!(holds(at(101.0, 299.0), 7), ResizingDiagonallyUp);
        assert_eq!(
            holds(at(388.0, 112.0), 8),
            Grab,
            "covers the other's button"
        );
        assert_eq!(at(588.0, 112.0), Some(Target::Close(8)));
        let front = [windows[1], windows[0]];
        let preview = Preview {
            windows: &front,
            ..preview
        };
        let at = preview.target(screen, Point::new(398.0, 122.0));
        assert_eq!(at, Some(Target::Close(7)));

        // two lights in the same place: the selected one can be moved away
        glint.lights.push(glint.lights[0]);
        for selected in [0, 1] {
            let preview = Preview {
                glint: &glint,
                selected,
                ..preview
            };
            let at = preview.target(screen, Point::new(410.0, 12.0));
            assert_eq!(at, Some(Target::Light(selected)));
        }
    }

    #[test]
    fn lights_mix_where_they_meet() {
        let shape = Rectangle::new(Point::new(400.0, 300.0), Size::new(800.0, 300.0));
        let light = |x: f32, color| Light {
            place: [x, 0.0],
            brightness: 0.5,
            reflection: 0.0,
            falloff: 0.0,
            color,
            // ends at the middle, so it can't mix with the glint
            reflection_length: 0.5,
            ..Default::default()
        };
        let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let top = Point::new(800.0, 300.0);
        assert_eq!(shine(&[], shape, top), ([0.0; 3], 0.0));
        assert_eq!(shine(&[light(0.5, red)], shape, top), (red, 0.5));
        let both = shine(&[light(0.5, red), light(0.5, blue)], shape, top);
        assert_eq!(both, ([0.5, 0.0, 0.5], 0.75));
        // far apart, each keeps its own color
        let apart = [light(0.0, red), light(1.0, blue)];
        assert_eq!(shine(&apart, shape, Point::new(400.0, 300.0)).0, red);
        assert_eq!(shine(&apart, shape, Point::new(1200.0, 300.0)).0, blue);
        // the lamp is 300 of 900 above this point
        let real = Light {
            falloff: 1.0,
            range: 300.0 / 900.0,
            ..light(0.5, red)
        };
        let (_, cover) = shine(&[real], shape, top);
        assert!((cover - 0.25).abs() < 1e-4, "{cover}");

        let mirrored = Light {
            length: 0.5,
            reflection: 1.0,
            reflection_color: Some(blue),
            ..light(0.5, red)
        };
        assert_eq!(shine(&[mirrored], shape, top), (red, 0.5));
        let bottom = Point::new(800.0, 600.0);
        assert_eq!(shine(&[mirrored], shape, bottom), (blue, 0.5));
    }

    #[test]
    fn mixed_lights_are_real_colors() {
        // rounding made this a tiny bit brighter than white, which crashed the app
        let light = |x: f32, red: f32| Light {
            place: [x, 0.4],
            color: [1.0, red, red],
            brightness: 0.62,
            ..Default::default()
        };
        let lights = [light(0.45, 1.0), light(0.34, 0.15)];
        let shape = Rectangle::new(Point::new(180.0, 130.0), Size::new(760.0, 500.0));
        for x in 0..760 {
            let at = Point::new(180.0 + x as f32, 130.0);
            let (color, cover) = shine(&lights, shape, at);
            for value in color.into_iter().chain([cover]) {
                assert!((0.0..=1.0).contains(&value), "{value} at {x}");
            }
        }
    }

    #[test]
    fn dot_jumps_onto_close_center_lines() {
        let screen = Rectangle::new(Point::new(30.0, 12.0), Size::new(400.0, 200.0));
        let dragged =
            |x: f32, y: f32| snap(screen, place_at(screen, Point::new(230.0 + x, 112.0 + y)));
        assert_eq!(dragged(7.0, -7.0), [0.5, 0.5]);
        assert_eq!(dragged(-7.0, 50.0), [0.5, 0.75]);
        assert_eq!(dragged(100.0, 7.0), [0.75, 0.5]);
        assert_eq!(dragged(-10.0, 10.0), [0.475, 0.55]);
    }

    #[test]
    fn fade_goes_from_one_to_zero() {
        let glow = |softness| {
            let at = Point::new(90.0, 0.0);
            glow(at, Point::ORIGIN, 100.0, softness)
        };
        assert!(glow(0.0) == 1.0 && glow(1.0) < 0.05, "hard and soft edge");
        let values = [0.0, 0.5, 0.7, 0.9, 2.0].map(|value| fade(value, 0.5, 0.9));
        assert_eq!((values[0], values[1]), (1.0, 1.0));
        assert!((values[2] - 0.5).abs() < 1e-4);
        assert_eq!((values[3], values[4]), (0.0, 0.0));
    }

    #[test]
    fn outline_is_closed_and_fine_enough() {
        let points = outline(
            Rectangle::new(Point::new(10.0, 20.0), Size::new(700.0, 60.0)),
            30.0,
        );
        assert!(points[0].distance(points[points.len() - 1]) < 0.01);
        assert!(points.windows(2).all(|p| p[0].distance(p[1]) <= 6.1));
    }
}
