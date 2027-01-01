// SPDX-License-Identifier: GPL-3.0-only

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// HolyGlint: lights that shine on the outlines of windows, the bar and popups
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "File", into = "File")]
pub struct GlintConfig {
    pub enabled: bool,
    /// A line around the bar, for bars without an outline of their own
    pub bar_outline: bool,
    /// `None` is the color of the active window's outline
    pub bar_outline_color: Option<[f32; 3]>,
    /// 0 is closed all around, 1 leaves only the upper edge
    pub bar_outline_fade: f32,
    /// At least one, and up to [`Self::MAX_LIGHTS`]
    pub lights: Vec<Light>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Light {
    pub color: [f32; 3],
    /// 0 to 1
    pub brightness: f32,
    /// How far the glint reaches, 1 is normal
    pub length: f32,
    /// 0 ends it with a hard edge, 1 lets it fade out slowly
    pub softness: f32,
    /// Strength of the reflection on the opposite side, 0 to 1
    pub reflection: f32,
    /// Compared to the length of the glint
    pub reflection_length: f32,
    /// `None` is the color of the light
    pub reflection_color: Option<[f32; 3]>,
    /// At this distance it is half as bright, 1 is the height of the screen
    pub range: f32,
    /// How much darker it gets with distance: 0 not at all, 1 like real light
    pub falloff: f32,
    /// As a fraction of the screen
    pub place: [f32; 2],
    /// Where it shines
    pub windows: bool,
    pub bar: bool,
    pub popups: bool,
    pub animation: Animation,
    /// 1 is normal
    pub speed: f32,
}

/// How far each light is in its animation, from 0 to 1
pub type Phases = [f32; GlintConfig::MAX_LIGHTS];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Animation {
    #[default]
    Off,
    /// A streak runs through the glint.
    Shine,
    /// The glint flashes up, and once more but weaker.
    Gleam,
    /// The glint gets darker and brighter again.
    Pulse,
    /// The colors of the rainbow flow along the glint.
    Rainbow,
}

/// What an animated light looks like at some moment. Its brightness can be above 1, which makes more of the glint shine fully. As long as it stays the same, nothing has to be drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub light: Light,
    /// Where the middle of the streak is, from -[`Self::STREAK_END`] to [`Self::STREAK_END`].
    /// The glint reaches from -1 to 1.
    pub streak: Option<f32>,
    /// How far the rainbow has moved, from 0 to 1. It is drawn instead of the light's color.
    pub hue: Option<f32>,
}

impl Look {
    /// The streak is outside of the glint here, half of it is 0.4 wide.
    pub const STREAK_END: f32 = 1.4;
}

/// What is saved. The first light is not in a list, so versions that know only one can read it too.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct File {
    enabled: bool,
    color: [f32; 3],
    brightness: f32,
    length: f32,
    reflection: f32,
    light: [f32; 2],
    windows: bool,
    bar: bool,
    bar_outline: bool,
    popups: bool,
    range: f32,
    falloff: f32,
    softness: f32,
    reflection_length: f32,
    reflection_color: Option<[f32; 3]>,
    bar_outline_color: Option<[f32; 3]>,
    bar_outline_fade: f32,
    animation: Animation,
    speed: f32,
    more_lights: Vec<Light>,
}

impl From<File> for GlintConfig {
    fn from(file: File) -> Self {
        let first = Light {
            color: file.color,
            brightness: file.brightness,
            length: file.length,
            softness: file.softness,
            reflection: file.reflection,
            reflection_length: file.reflection_length,
            reflection_color: file.reflection_color,
            range: file.range,
            falloff: file.falloff,
            place: file.light,
            windows: file.windows,
            bar: file.bar,
            popups: file.popups,
            animation: file.animation,
            speed: file.speed,
        };
        Self {
            enabled: file.enabled,
            bar_outline: file.bar_outline,
            bar_outline_color: file.bar_outline_color,
            bar_outline_fade: file.bar_outline_fade,
            lights: [vec![first], file.more_lights].concat(),
        }
    }
}

impl From<GlintConfig> for File {
    fn from(config: GlintConfig) -> Self {
        let mut lights = config.lights.into_iter();
        let first = lights.next().unwrap_or_default();
        Self {
            enabled: config.enabled,
            color: first.color,
            brightness: first.brightness,
            length: first.length,
            reflection: first.reflection,
            light: first.place,
            windows: first.windows,
            bar: first.bar,
            bar_outline: config.bar_outline,
            popups: first.popups,
            range: first.range,
            falloff: first.falloff,
            softness: first.softness,
            reflection_length: first.reflection_length,
            reflection_color: first.reflection_color,
            bar_outline_color: config.bar_outline_color,
            bar_outline_fade: config.bar_outline_fade,
            animation: first.animation,
            speed: first.speed,
            more_lights: lights.collect(),
        }
    }
}

impl Default for File {
    fn default() -> Self {
        GlintConfig::default().into()
    }
}

impl Default for GlintConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bar_outline: false,
            bar_outline_color: None,
            bar_outline_fade: 0.5,
            lights: vec![Light::default()],
        }
    }
}

impl Default for Light {
    fn default() -> Self {
        Self {
            color: [1.0; 3],
            brightness: 1.0,
            length: 1.0,
            softness: 1.0,
            reflection: 0.5,
            reflection_length: 1.0,
            reflection_color: None,
            range: 1.0,
            falloff: 1.0,
            place: [0.5, 0.0],
            windows: true,
            bar: true,
            popups: true,
            animation: Animation::Off,
            speed: 1.0,
        }
    }
}

fn limit(value: f32, range: RangeInclusive<f32>, normal: f32) -> f32 {
    if value.is_nan() {
        normal
    } else {
        value.clamp(*range.start(), *range.end())
    }
}

fn limit_color(color: [f32; 3]) -> [f32; 3] {
    color.map(|c| limit(c, 0.0..=1.0, 1.0))
}

impl GlintConfig {
    /// As many as cosmic-comp's rounded_outline.frag draws
    pub const MAX_LIGHTS: usize = 4;

    /// The file can be edited by hand, so nothing in it is trusted to be in range.
    pub fn clamped(mut self) -> Self {
        let normal = Self::default();
        self.bar_outline_color = self.bar_outline_color.map(limit_color);
        self.bar_outline_fade = limit(self.bar_outline_fade, 0.0..=1.0, normal.bar_outline_fade);
        self.lights.truncate(Self::MAX_LIGHTS);
        for light in &mut self.lights {
            *light = light.clamped();
        }
        self
    }

    /// Whether anything that can be seen is moving
    pub fn animated(&self) -> bool {
        self.enabled
            && self.lights.iter().any(|light| {
                light.animation != Animation::Off
                    && light.brightness > 0.0
                    && (light.windows || light.bar || light.popups)
            })
    }

    pub fn looks(&self, phases: &Phases) -> Vec<Look> {
        let lights = self.lights.iter().zip(phases);
        lights.map(|(light, phase)| light.look(*phase)).collect()
    }

    /// Adds the time that passed, so a new speed doesn't make the animations jump.
    pub fn advance(&self, phases: &mut Phases, seconds: f32) {
        for (light, phase) in self.lights.iter().zip(phases) {
            let rounds = seconds * light.speed / light.animation.seconds();
            *phase = (*phase + rounds).fract();
        }
    }

    /// How long nothing has to be drawn, in seconds and at least one `picture`. Not longer than a moment, because the
    /// settings can change meanwhile.
    pub fn rest(&self, phases: &Phases, picture: f32) -> f32 {
        let now = self.looks(phases);
        let (mut ahead, mut rest) = (*phases, 0.0);
        while rest < 0.25 {
            self.advance(&mut ahead, picture);
            rest += picture;
            if self.looks(&ahead) != now {
                break;
            }
        }
        rest
    }
}

impl Animation {
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::Shine,
        Self::Gleam,
        Self::Pulse,
        Self::Rainbow,
    ];

    /// How long one round takes at normal speed
    fn seconds(self) -> f32 {
        match self {
            Self::Rainbow => 6.0,
            _ => 4.0,
        }
    }
}

impl Light {
    pub const SPEED: RangeInclusive<f32> = 0.25..=3.0;
    pub const LENGTH: RangeInclusive<f32> = 0.25..=3.0;
    pub const RANGE: RangeInclusive<f32> = 0.1..=3.0;
    pub const FALLOFF: RangeInclusive<f32> = 0.0..=2.0;

    fn clamped(self) -> Self {
        let normal = Self::default();
        let unit = |value, normal| limit(value, 0.0..=1.0, normal);
        Self {
            color: limit_color(self.color),
            brightness: unit(self.brightness, normal.brightness),
            length: limit(self.length, Self::LENGTH, normal.length),
            softness: unit(self.softness, normal.softness),
            reflection: unit(self.reflection, normal.reflection),
            reflection_length: limit(self.reflection_length, Self::LENGTH, 1.0),
            reflection_color: self.reflection_color.map(limit_color),
            range: limit(self.range, Self::RANGE, normal.range),
            falloff: limit(self.falloff, Self::FALLOFF, normal.falloff),
            place: [
                unit(self.place[0], normal.place[0]),
                unit(self.place[1], normal.place[1]),
            ],
            speed: limit(self.speed, Self::SPEED, normal.speed),
            ..self
        }
    }

    pub fn look(&self, phase: f32) -> Look {
        // slow changes need fewer pictures: nobody can see smaller steps than these
        let steps = |count: f32| (phase * count).floor() / count;
        let mut look = Look {
            light: *self,
            streak: None,
            hue: None,
        };
        let light = &mut look.light;
        match self.animation {
            Animation::Off => {}
            Animation::Shine => {
                let way = (phase / 0.5).min(1.0);
                look.streak = Some((2.0 * way - 1.0) * Look::STREAK_END);
            }
            Animation::Gleam => {
                let flash = |start: f32| {
                    let since = phase - start;
                    let rise = (since / 0.06).clamp(0.0, 1.0);
                    let fall = (1.0 - (since - 0.06) / 0.3).clamp(0.0, 1.0);
                    rise * fall * fall
                };
                let flash = flash(0.0).max(0.5 * flash(0.26));
                let white = |color: [f32; 3]| color.map(|c| c + (1.0 - c) * 0.5 * flash.powi(3));
                light.brightness *= 0.55 + 1.45 * flash;
                light.length *= 1.0 + 0.5 * flash;
                light.color = white(light.color);
                light.reflection_color = light.reflection_color.map(white);
            }
            Animation::Pulse => {
                let turn = steps(120.0) * std::f32::consts::TAU;
                light.brightness *= 0.625 + 0.375 * turn.cos();
            }
            Animation::Rainbow => look.hue = Some(steps(180.0)),
        }
        look
    }

    /// How much of it arrives at this distance, which is measured like the range.
    /// With a falloff of 1 that is the inverse-square law for a lamp that hangs `range` in front of the screen.
    pub fn arrives(&self, distance: f32) -> f32 {
        (1.0 + (distance / self.range).powi(2)).powf(-self.falloff)
    }

    /// Where the glint sits on an outline of this size, and how far it reaches from there.
    /// Everything is in pixels from the outline's top left corner.
    pub fn spot(&self, size: [f32; 2], light: [f32; 2]) -> ([f32; 2], f32) {
        let center = size.map(|s| s / 2.0);
        let mut dir = [light[0] - center[0], light[1] - center[1]];
        if dir[0].abs() < 1.0 && dir[1].abs() < 1.0 {
            // the light is right in the middle and shines everywhere, so pick the top
            dir = [0.0, -1.0];
        }
        let steps = (center[0] / dir[0].abs().max(0.001)).min(center[1] / dir[1].abs().max(0.001));
        let spot = [center[0] + dir[0] * steps, center[1] + dir[1] * steps];
        let reach = (0.3 * (size[0] + size[1])).clamp(120.0, 420.0) * self.length;
        (spot, reach)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_values_are_limited() {
        let broken = Light {
            color: [f32::NAN, -5.0, 1e9],
            brightness: f32::INFINITY,
            length: 0.0,
            reflection: f32::NAN,
            range: 0.0,
            falloff: f32::NAN,
            softness: -1.0,
            reflection_length: 99.0,
            reflection_color: Some([2.0, 0.5, f32::NAN]),
            place: [-3.0, f32::NAN],
            speed: 1e9,
            ..Default::default()
        }
        .clamped();
        assert_eq!(broken.color, [1.0, 0.0, 1.0]);
        assert_eq!((broken.brightness, broken.length), (1.0, 0.25));
        assert_eq!((broken.reflection, broken.place), (0.5, [0.0, 0.0]));
        assert_eq!((broken.range, broken.falloff), (0.1, 1.0));
        assert_eq!((broken.softness, broken.reflection_length), (0.0, 3.0));
        assert_eq!(broken.reflection_color, Some([1.0, 0.5, 1.0]));
        assert_eq!(broken.speed, 3.0);
        assert_eq!(GlintConfig::default().clamped(), GlintConfig::default());

        let crowd = GlintConfig {
            lights: vec![Light::default(); 9],
            ..Default::default()
        };
        assert_eq!(crowd.clamped().lights.len(), GlintConfig::MAX_LIGHTS);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let parsed: GlintConfig =
            ron::from_str("(brightness: 0.5, someday: 3, more_lights: [(length: 2.0)])").unwrap();
        let first = Light {
            brightness: 0.5,
            ..Default::default()
        };
        let second = Light {
            length: 2.0,
            ..Default::default()
        };
        assert_eq!(parsed.lights, [first, second]);
        assert!(parsed.enabled);
    }

    #[test]
    fn one_light_is_saved_like_before_there_were_several() {
        let old = "(enabled:false,color:(1.0,0.5,0.0),brightness:0.62,length:0.95,reflection:0.29,\
                   light:(0.25,0.75),windows:true,bar:false,bar_outline:true,popups:false";
        let mut config: GlintConfig = ron::from_str(&format!("{old})")).unwrap();
        let first = config.lights[0];
        assert_eq!(
            (first.place, first.bar, first.popups),
            ([0.25, 0.75], false, false)
        );
        assert_eq!((config.enabled, config.bar_outline), (false, true));

        config.bar_outline_color = Some([0.0, 0.5, 1.0]);
        config.lights.push(Light {
            reflection_color: Some([1.0, 0.0, 0.0]),
            ..Default::default()
        });
        let saved = ron::to_string(&config).unwrap();
        assert!(saved.starts_with(old), "{saved}");
        assert_eq!(ron::from_str::<GlintConfig>(&saved).unwrap(), config);
    }

    #[test]
    fn versions_without_animations_can_read_it() {
        #[derive(Deserialize)]
        struct Old {
            brightness: f32,
            more_lights: Vec<OldLight>,
        }
        #[derive(Deserialize)]
        struct OldLight {
            length: f32,
        }
        for animation in Animation::ALL {
            let light = Light {
                animation,
                brightness: 0.5,
                length: 2.0,
                ..Default::default()
            };
            let config = GlintConfig {
                lights: vec![light; 2],
                ..Default::default()
            };
            let saved = ron::to_string(&config).unwrap();
            let name = format!("animation:{animation:?},");
            assert_eq!(saved.matches(&name).count(), 2, "{saved}");
            assert_eq!(ron::from_str::<GlintConfig>(&saved).unwrap(), config);
            let old: Old = ron::from_str(&saved).unwrap();
            assert_eq!((old.brightness, old.more_lights[0].length), (0.5, 2.0));
        }
    }

    fn animated(animation: Animation) -> GlintConfig {
        let light = Light {
            animation,
            ..Default::default()
        };
        GlintConfig {
            lights: vec![light],
            ..Default::default()
        }
    }

    #[test]
    fn animations_add_up() {
        let mut config = animated(Animation::Shine);
        let mut phases = Phases::default();
        let mut second = |config: &GlintConfig| {
            for _ in 0..60 {
                config.advance(&mut phases, 1.0 / 60.0);
            }
            phases[0]
        };
        assert!((second(&config) - 0.25).abs() < 1e-3);
        config.lights[0].speed = 2.0;
        assert!((second(&config) - 0.75).abs() < 1e-3);
        assert!((second(&config) - 0.25).abs() < 1e-3, "starts again");

        let mut phases = Phases::default();
        config.advance(&mut phases, 100_000.3);
        assert!((0.0..1.0).contains(&phases[0]), "after sleep");
    }

    #[test]
    fn rests_until_something_changes() {
        let rest = |animation, phase| animated(animation).rest(&[phase; 4], 1.0 / 60.0) * 60.0;
        assert_eq!(rest(Animation::Shine, 0.2).round(), 1.0);
        assert!(rest(Animation::Shine, 0.6) >= 15.0);
        assert!(rest(Animation::Gleam, 0.7) >= 15.0);
        assert_eq!(rest(Animation::Rainbow, 0.0001).round(), 2.0);
        // the busiest light decides
        let mut mixed = animated(Animation::Gleam);
        mixed.lights.push(animated(Animation::Shine).lights[0]);
        assert_eq!(
            (mixed.rest(&[0.7, 0.2, 0.0, 0.0], 1.0 / 60.0) * 60.0).round(),
            1.0
        );
    }

    #[test]
    fn only_lights_that_can_be_seen_are_animated() {
        assert!(!GlintConfig::default().animated());
        let shine = animated(Animation::Shine);
        assert!(shine.animated());
        let off = GlintConfig {
            enabled: false,
            ..shine.clone()
        };
        assert!(!off.animated());
        for light in [
            Light {
                brightness: 0.0,
                ..shine.lights[0]
            },
            Light {
                windows: false,
                bar: false,
                popups: false,
                ..shine.lights[0]
            },
        ] {
            let lights = vec![Light::default(), light];
            assert!(
                !GlintConfig {
                    lights,
                    ..shine.clone()
                }
                .animated()
            );
        }
    }

    #[test]
    fn looks_change_during_a_round() {
        let look = |animation, phase| animated(animation).lights[0].look(phase);
        for (phase, brightness) in [(0.0, 1.0), (0.5, 0.25), (1.0, 1.0)] {
            let pulse = look(Animation::Pulse, phase).light.brightness;
            assert!((pulse - brightness).abs() < 1e-3);
        }
        for (phase, streak) in [(0.0, -1.4), (0.25, 0.0), (0.5, 1.4), (0.9, 1.4)] {
            let shine = look(Animation::Shine, phase).streak.unwrap();
            assert!((shine - streak).abs() < 1e-3);
        }
        let gleam = |phase| {
            let light = look(Animation::Gleam, phase).light;
            (light.brightness, light.length)
        };
        assert_eq!((gleam(0.06), gleam(0.0)), ((2.0, 1.5), (0.55, 1.0)));
        assert_eq!(gleam(0.7), gleam(0.0), "a break");
        assert!(gleam(0.32).0 > gleam(0.25).0, "the second flash");
        let off = Light::default();
        assert_eq!(off.look(0.3), off.look(0.6));
    }

    #[test]
    fn only_as_many_pictures_as_can_be_seen() {
        for (animation, most) in [
            (Animation::Off, 0),
            (Animation::Shine, 125),
            (Animation::Gleam, 155),
            (Animation::Pulse, 120),
            (Animation::Rainbow, 120),
        ] {
            let config = animated(animation);
            let mut phases = Phases::default();
            let mut pictures = 0;
            // four seconds
            for _ in 0..240 {
                let before = config.looks(&phases);
                config.advance(&mut phases, 1.0 / 60.0);
                pictures += usize::from(config.looks(&phases) != before);
            }
            assert!(
                pictures <= most && pictures >= most * 3 / 4,
                "{animation:?} {pictures}"
            );
        }
    }

    #[test]
    fn light_gets_darker_with_distance() {
        let light = |range, falloff| Light {
            range,
            falloff,
            ..Default::default()
        };
        let real = light(0.5, 1.0);
        assert_eq!([0.0, 0.5, 1.0].map(|d| real.arrives(d)), [1.0, 0.5, 0.2]);
        // far away, twice the distance is a quarter of the light
        assert!((real.arrives(20.0) / real.arrives(40.0) - 4.0).abs() < 0.01);
        assert_eq!(light(0.1, 0.0).arrives(3.0), 1.0);
        assert!(light(0.5, 2.0).arrives(1.0) < real.arrives(1.0));
    }

    #[test]
    fn spot_faces_the_light() {
        // A 422x298 window with its middle at (380, 460) on a 1280 wide screen, measured in the approved build
        let ([x, y], reach) = Light::default().spot([422.0, 298.0], [471.0, -311.0]);
        assert_eq!((x.round(), y.round().abs()), (295.0, 0.0));
        assert_eq!(reach.round(), 216.0);
        // light to the right of it
        let ([x, y], _) = Light::default().spot([400.0, 200.0], [900.0, 100.0]);
        assert_eq!((x.round(), y.round()), (400.0, 100.0));
    }

    #[test]
    fn light_in_the_middle_still_lands_on_the_outline() {
        let (spot, _) = Light::default().spot([400.0, 200.0], [200.0, 100.0]);
        assert_eq!(spot, [200.0, 0.0]);
        for size in [[0.0, 0.0], [1.0, 1.0], [5120.0, 48.0]] {
            let ([x, y], reach) = Light::default().spot(size, [0.0, 0.0]);
            assert!(x.is_finite() && y.is_finite() && reach > 0.0, "{size:?}");
        }
    }
}
