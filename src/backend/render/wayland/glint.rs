use std::time::{Duration, Instant};

use calloop::timer::{TimeoutAction, Timer};
use cosmic_comp_config::glint::Light;
use smithay::{
    backend::renderer::{
        ImportAll, Renderer,
        element::{Element, Id, Kind, RenderElement},
        glow::GlowRenderer,
        utils::{CommitCounter, DamageSet},
    },
    desktop::LayerSurface,
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Buffer, Logical, Physical, Rectangle, Scale, user_data::UserDataMap},
    wayland::{compositor::with_states, shell::wlr_layer::Layer},
};

use tracing::warn;

use super::SurfaceRenderElement;
use crate::{
    backend::render::{
        GLINT, GLINT_PHASES, IndicatorShader, element::AsGlowRenderer, hollow::HollowShaderElement,
    },
    shell::Shell,
    state::State,
    utils::prelude::*,
    wayland::handlers::background_effect::ComputedBlurRegionCachedState,
};

/// Smooth for something this calm, also on faster screens
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// Starts or stops the clock of the animated lights. Call this when the settings are different.
pub fn animate(state: &mut State) {
    let animated = GLINT.read().animated();
    if animated == state.common.glint_timer.is_some() {
        return;
    }
    let events = state.common.event_loop_handle.clone();
    if let Some(timer) = state.common.glint_timer.take() {
        events.remove(timer);
        return;
    }
    let mut last = Instant::now();
    let timer = events.insert_source(Timer::from_duration(FRAME), move |_, _, state| {
        let passed = last.elapsed().as_secs_f32();
        last = Instant::now();
        let (changed, rest) = {
            let (glint, mut phases) = (GLINT.read(), GLINT_PHASES.write());
            let before = glint.looks(&phases);
            glint.advance(&mut phases, passed);
            let rest = glint.rest(&phases, FRAME.as_secs_f32());
            (
                glint.looks(&phases) != before,
                Duration::from_secs_f32(rest),
            )
        };
        if !changed {
            return TimeoutAction::ToDuration(rest);
        }
        for output in outputs_with_glint(&state.common.shell.read()) {
            state.backend.schedule_render(&output);
        }
        TimeoutAction::ToDuration(rest)
    });
    match timer {
        Ok(timer) => state.common.glint_timer = Some(timer),
        Err(err) => warn!(?err, "The lights can't be animated"),
    }
}

/// A fullscreen window sets the pace of its screen itself, and covers all outlines.
fn outputs_with_glint(shell: &Shell) -> Vec<Output> {
    if shell.session_lock.is_some() {
        return Vec::new();
    }
    let seat = shell.seats.last_active();
    let fullscreen = |output: &&Output| {
        let active = shell.workspaces.active(output);
        active.is_some_and(|(_, workspace)| workspace.get_fullscreen(seat).is_some())
    };
    let outputs = shell.outputs().filter(|output| !fullscreen(output));
    outputs.cloned().collect()
}

/// Glint over the border that a popup, panel or launcher draws itself, or a bar's outline.
pub struct GlintElement(HollowShaderElement);

/// `bar_line` is the normal color for its outline if this is a bar.
/// Only surfaces that announced rounded corners get one, others have no border we know of.
pub fn push_glint<R>(
    renderer: &R,
    surface: &WlSurface,
    geometry: Rectangle<i32, Logical>,
    radii: [u8; 4],
    alpha: f32,
    scale: f64,
    bar_line: Option<[f32; 3]>,
    push: &mut dyn FnMut(SurfaceRenderElement<R>),
) where
    R: Renderer + ImportAll + AsGlowRenderer,
    R::TextureId: Clone + 'static,
{
    let shines: fn(&Light) -> bool = if bar_line.is_some() {
        |light| light.bar
    } else {
        |light| light.popups
    };
    let config = GLINT.read();
    let shiny = config.enabled && config.lights.iter().any(shines);
    let line = bar_line.filter(|_| config.bar_outline).map(|color| {
        let color = config.bar_outline_color.unwrap_or(color);
        (color, config.bar_outline_fade)
    });
    drop(config);
    if !(shiny || line.is_some()) || radii == [0; 4] || geometry.is_empty() {
        return;
    }
    // Lives as long as the surface, so the shader cache can drop its entry afterwards.
    struct GlintId(Id);
    let key = with_states(surface, |states| {
        states
            .data_map
            .get_or_insert_threadsafe(|| GlintId(Id::new()))
            .0
            .clone()
    });
    let outline = IndicatorShader::glint(
        renderer,
        key,
        geometry.as_local(),
        radii,
        alpha,
        scale,
        line,
        shines,
    );
    push(GlintElement(HollowShaderElement::outline(outline, 1, radii)).into());
}

pub fn is_bar(layer: &LayerSurface) -> bool {
    matches!(layer.namespace(), "Panel" | "Dock")
}

/// The bar hides by sliding its picture inside its surface, and only its blur region moves along.
/// Returns where its outline really is, or nothing while it is hidden and for the desktop itself.
pub fn slid_outline(
    layer: &LayerSurface,
    geometry: Rectangle<i32, Logical>,
    mut outline: Rectangle<i32, Logical>,
) -> Option<Rectangle<i32, Logical>> {
    if is_bar(layer) {
        outline.loc += with_states(layer.wl_surface(), |states| {
            let mut blur = states.cached_state.get::<ComputedBlurRegionCachedState>();
            let region = blur.current().blur_region.as_ref()?;
            region.first().map(|rect| rect.loc)
        })
        .unwrap_or_default();
    } else if matches!(layer.layer(), Layer::Background | Layer::Bottom) {
        // the desktop icons announce rounded corners, but have no border
        return None;
    }
    outline
        .intersection(geometry)
        .is_some_and(|visible| visible.size.w.min(visible.size.h) >= 8)
        .then_some(outline)
}

impl Element for GlintElement {
    fn id(&self) -> &Id {
        self.0.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.0.current_commit()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.0.src()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.0.geometry(scale)
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.0.damage_since(scale, commit)
    }

    fn alpha(&self) -> f32 {
        self.0.alpha()
    }

    fn kind(&self) -> Kind {
        self.0.kind()
    }
}

impl<R: Renderer + AsGlowRenderer> RenderElement<R> for GlintElement
where
    R::TextureId: 'static,
{
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error> {
        RenderElement::<GlowRenderer>::draw(
            &self.0,
            R::glow_frame_mut(frame),
            src,
            dst,
            damage,
            opaque_regions,
            cache,
        )
        .map_err(R::from_gles_error)
    }
}
