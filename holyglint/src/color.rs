// SPDX-License-Identifier: GPL-3.0-only

//! Picks a color: by eye in a field with a hue strip below it, or as exact numbers for R, G and B.

use cosmic::{
    Element, Renderer, Theme,
    cosmic_theme::palette::{FromColor, Hsv, Srgb},
    iced::{
        Alignment, Color, Event, Length, Point, Rectangle, Size, mouse,
        widget::canvas::{self, Action, Canvas, Frame, Geometry, Path, gradient::Linear},
    },
    widget::{self, color_picker::color_button},
};

use crate::picture::Picture;

const SWATCH: f32 = 48.0;
const SIZE: Size = Size::new(280.0, 192.0);
const FIELD: Rectangle = Rectangle {
    x: 12.0,
    y: 12.0,
    width: 256.0,
    height: 140.0,
};
const HUE: Rectangle = Rectangle {
    x: 12.0,
    y: 164.0,
    width: 256.0,
    height: 16.0,
};

#[derive(Debug, Clone)]
pub enum Change {
    Picked(Hsv),
    /// Which of R, G and B, and what its box says now
    Typed(usize, String),
}

pub struct Picker {
    color: [f32; 3],
    /// White, gray and black have no hue of their own, so the last one is kept here.
    hsv: Hsv,
    /// What the boxes say. An empty one leaves the color as it is.
    typed: [String; 3],
}

fn numbers(color: [f32; 3]) -> [u8; 3] {
    color.map(|c| (c * 255.0).round() as u8)
}

/// Only whole numbers, so the color is exactly what the boxes say
fn rgb(hsv: Hsv) -> [f32; 3] {
    let color = Srgb::from_color(hsv);
    numbers([color.red, color.green, color.blue]).map(|c| f32::from(c) / 255.0)
}

impl Picker {
    pub fn new(color: [f32; 3]) -> Self {
        Self {
            color,
            hsv: Hsv::from_color(Srgb::from(color)),
            typed: numbers(color).map(|c| c.to_string()),
        }
    }

    /// If the color was changed somewhere else, this one changes too.
    pub fn follow(&mut self, color: [f32; 3]) {
        if color == self.color {
            return;
        }
        self.color = color;
        self.typed = numbers(color).map(|c| c.to_string());
        self.aim(color);
    }

    fn aim(&mut self, color: [f32; 3]) {
        let mut hsv = Hsv::from_color(Srgb::from(color));
        if hsv.value == 0.0 {
            hsv.saturation = self.hsv.saturation;
        }
        if hsv.value == 0.0 || hsv.saturation == 0.0 {
            hsv.hue = self.hsv.hue;
        }
        self.hsv = hsv;
    }

    /// Returns the new color.
    pub fn update(&mut self, change: Change) -> [f32; 3] {
        let mut color = self.color;
        match change {
            Change::Picked(hsv) => {
                self.hsv = hsv;
                color = rgb(hsv);
                self.typed = numbers(color).map(|c| c.to_string());
            }
            Change::Typed(index, text) => {
                let text = text.trim();
                if text.is_empty() {
                    self.typed[index].clear();
                } else if let Ok(number) = text.parse::<u32>() {
                    let number = number.min(255);
                    self.typed[index] = number.to_string();
                    color[index] = number as f32 / 255.0;
                    self.aim(color);
                }
            }
        }
        self.color = color;
        color
    }

    /// Boxes for R, G and B
    pub fn numbers<M: Clone + 'static>(
        &self,
        change: impl Fn(Change) -> M + Clone + 'static,
    ) -> widget::Row<'_, M, Theme> {
        let space = cosmic::theme::spacing();
        let row = widget::row::with_capacity(4)
            .align_y(Alignment::Center)
            .spacing(space.space_xs);
        let boxes = ["R", "G", "B"].into_iter().enumerate();
        boxes.fold(row, |row, (index, name)| {
            let change = change.clone();
            let number = widget::text_input(
                numbers(self.color)[index].to_string(),
                self.typed[index].as_str(),
            )
            .select_on_focus(true)
            .on_input(move |text| change(Change::Typed(index, text)))
            .width(Length::Fixed(52.0));
            row.push(
                widget::row::with_capacity(2)
                    .push(widget::text::body(name))
                    .push(number)
                    .align_y(Alignment::Center)
                    .spacing(space.space_xxs / 2),
            )
        })
    }

    /// The color as a button that opens the field, with `more` below it.
    pub fn swatch<'a, M: Clone + 'static>(
        &'a self,
        height: f32,
        open: bool,
        show: impl Fn(bool) -> M,
        change: impl Fn(Change) -> M + 'static,
        more: Option<Element<'a, M>>,
    ) -> Element<'a, M> {
        let swatch = color_button(
            Some(show(!open)),
            Some(Color::from(self.color)),
            Length::Fill,
        )
        .width(Length::Fixed(SWATCH))
        .height(Length::Fixed(height));
        // below the swatch, and their right edges in line
        let below = Point::new(SWATCH - SIZE.width, height + 8.0);
        let mut popover = widget::popover(swatch).position(widget::popover::Position::Point(below));
        if open {
            let field = Canvas::new(Field(change, self.hsv))
                .width(Length::Fixed(SIZE.width))
                .height(Length::Fixed(SIZE.height));
            let more =
                more.map(|more| widget::container(more).padding([0.0, FIELD.x, FIELD.x, FIELD.x]));
            let popup = widget::column::with_capacity(2)
                .push(field)
                .push_maybe(more);
            popover = popover
                .popup(widget::container(popup).class(cosmic::theme::Container::Dropdown))
                .on_close(show(false));
        }
        popover.into()
    }
}

struct Field<F>(F, Hsv);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Field,
    Hue,
}

fn part_at(at: Point) -> Part {
    if at.y < (FIELD.y + FIELD.height + HUE.y) / 2.0 {
        Part::Field
    } else {
        Part::Hue
    }
}

fn pick(old: Hsv, part: Part, at: Point) -> Hsv {
    let along = |at: f32, start: f32, length: f32| ((at - start) / length).clamp(0.0, 1.0);
    match part {
        Part::Field => Hsv::new(
            old.hue,
            along(at.x, FIELD.x, FIELD.width),
            1.0 - along(at.y, FIELD.y, FIELD.height),
        ),
        // 360 would be 0 again and jump to the other end
        Part::Hue => Hsv::new(
            along(at.x, HUE.x, HUE.width) * 359.9,
            old.saturation,
            old.value,
        ),
    }
}

impl<F> Field<F> {
    fn paint(&self, frame: &mut Frame) {
        let full = |hue: f32| Color::from(Srgb::from_color(Hsv::new(hue, 1.0, 1.0)));
        let hue = self.1.hue.into_positive_degrees();

        // White to the hue, and black over it from the bottom: the same as working out every pixel, but fast.
        let right = Point::new(FIELD.x + FIELD.width, FIELD.y);
        let bottom = Point::new(FIELD.x, FIELD.y + FIELD.height);
        for gradient in [
            Linear::new(FIELD.position(), right)
                .add_stop(0.0, Color::WHITE)
                .add_stop(1.0, full(hue)),
            Linear::new(FIELD.position(), bottom)
                .add_stop(0.0, Color::TRANSPARENT)
                .add_stop(1.0, Color::BLACK),
        ] {
            frame.fill_rectangle(FIELD.position(), FIELD.size(), gradient);
        }
        let strip = (0..=6).fold(
            Linear::new(HUE.position(), Point::new(HUE.x + HUE.width, HUE.y)),
            |strip, step| strip.add_stop(step as f32 / 6.0, full(step as f32 * 60.0)),
        );
        frame.fill_rectangle(HUE.position(), HUE.size(), strip);

        let [r, g, b] = rgb(self.1);
        for (at, color) in [
            (
                Point::new(
                    FIELD.x + self.1.saturation * FIELD.width,
                    FIELD.y + (1.0 - self.1.value) * FIELD.height,
                ),
                Color::from_rgb(r, g, b),
            ),
            (
                Point::new(HUE.x + hue / 360.0 * HUE.width, HUE.y + HUE.height / 2.0),
                full(hue),
            ),
        ] {
            // dark around light, to be seen on any color
            for (radius, color) in [(9.0, Color::BLACK), (8.0, Color::WHITE), (6.0, color)] {
                frame.fill(&Path::circle(at, radius), color);
            }
        }
    }
}

#[derive(Default)]
struct State {
    dragged: Option<Part>,
    picture: Picture<Hsv>,
}

impl<M, F: Fn(Change) -> M> canvas::Program<M, Theme, Renderer> for Field<F> {
    type State = State;

    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<M>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.dragged = cursor.position_in(bounds).map(part_at);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragged = None;
                return None;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {}
            _ => return None,
        }
        let part = state.dragged?;
        let at = cursor.position()?;
        let hsv = pick(self.1, part, Point::new(at.x - bounds.x, at.y - bounds.y));
        Some(Action::publish(self.0(Change::Picked(hsv))).and_capture())
    }

    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let paint = |frame: &mut Frame| self.paint(frame);
        state.picture.draw(renderer, bounds.size(), self.1, paint)
    }

    fn mouse_interaction(
        &self,
        state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragged.is_some() || cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: [f32; 3] = [0.0, 0.0, 1.0];

    #[test]
    fn typed_numbers_are_the_color() {
        let mut picker = Picker::new(BLUE);
        let mut typed = |index, text: &str| {
            let color = picker.update(Change::Typed(index, text.into()));
            (numbers(color), picker.typed[index].clone())
        };
        assert_eq!(typed(0, "174"), ([174, 0, 255], "174".into()));
        assert_eq!(typed(0, "999"), ([255, 0, 255], "255".into()));
        assert_eq!(typed(1, " 05"), ([255, 5, 255], "5".into()));
        // nothing yet, or nothing useful: the color stays
        assert_eq!(typed(2, ""), ([255, 5, 255], String::new()));
        for nonsense in ["-1", "ff", "99999999999", "1.5"] {
            assert_eq!(typed(2, nonsense), ([255, 5, 255], String::new()));
        }
    }

    #[test]
    fn any_page_can_show_it() {
        #[derive(Clone)]
        enum Other {
            Show,
            Color,
        }
        let picker = Picker::new(BLUE);
        let _: Element<Other> = picker.numbers(|_| Other::Color).into();
        let _ = picker.swatch(26.0, true, |_| Other::Show, |_| Other::Color, None);
    }

    #[test]
    fn hue_survives_white_and_black() {
        let mut picker = Picker::new(BLUE);
        for (corner, color) in [
            (FIELD.position(), [1.0; 3]),
            (Point::new(-50.0, 151.9), [0.0; 3]),
        ] {
            let mut picked = pick(picker.hsv, Part::Field, corner);
            picked.value = picked.value.round();
            assert_eq!(picker.update(Change::Picked(picked)), color);
            assert_eq!(picker.hsv.hue.into_positive_degrees(), 240.0);
            // the same when it was not picked here
            let mut other = Picker::new(BLUE);
            other.follow(color);
            assert_eq!(other.hsv.hue.into_positive_degrees(), 240.0);
        }
        let back = pick(picker.hsv, Part::Field, Point::new(900.0, -900.0));
        assert_eq!(picker.update(Change::Picked(back)), BLUE);
    }

    #[test]
    fn dragging_reaches_every_edge_and_no_further() {
        let old = Hsv::new(120.0, 0.5, 0.5);
        let end = pick(old, Part::Hue, Point::new(9000.0, 0.0));
        assert!((359.0..360.0).contains(&end.hue.into_positive_degrees()));
        assert_eq!((end.saturation, end.value), (0.5, 0.5));
        let corner = pick(old, Part::Field, Point::new(-9.0, 9000.0));
        assert_eq!((corner.saturation, corner.value), (0.0, 0.0));
        assert_eq!(part_at(Point::new(20.0, 150.0)), Part::Field);
        assert_eq!(part_at(Point::new(20.0, 165.0)), Part::Hue);
    }

    #[test]
    fn numbers_come_back_from_the_field() {
        for color in [[174, 194, 195], [1, 2, 3], [255, 254, 0], [90, 90, 91]] {
            let color = color.map(|c: u8| f32::from(c) / 255.0);
            assert_eq!(rgb(Picker::new(color).hsv), color);
        }
    }
}
