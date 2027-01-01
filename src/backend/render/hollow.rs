use smithay::{
    backend::renderer::{
        element::{Element, Id, Kind, RenderElement, UnderlyingStorage},
        gles::{GlesError, element::PixelShaderElement},
        glow::{GlowFrame, GlowRenderer},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Rectangle, Scale, Size, user_data::UserDataMap},
};

/// Wraps a shader element that is see-through in the middle, like a window border or a
/// window shadow. We skip the damage that falls in the see-through part, so when a client
/// redraws its whole window every frame, the shader only runs along the edges.
#[derive(Debug, Clone)]
pub struct HollowShaderElement {
    elem: PixelShaderElement,
    // the see-through parts, as distances from the element's edges in its own units
    holes: [[f64; 4]; 2],
}

impl HollowShaderElement {
    pub fn new(elem: PixelShaderElement, insets: [f64; 4]) -> Self {
        Self {
            elem,
            holes: [insets; 2],
        }
    }

    /// An outline `thickness` wide, with rounded corners up to `radius`. Everything inside it is transparent.
    pub fn outline(elem: PixelShaderElement, thickness: u8, radius: [u8; 4]) -> Self {
        Self {
            elem,
            holes: inside_outline(thickness, radius),
        }
    }

    /// Returns the parts of `damage` (relative to `dst`) that are outside the holes.
    /// `src` is the part of the element that's being drawn. That's usually all of it, but it's
    /// less when the element is cropped, for example with zoom or a window hanging off the screen.
    fn damage_outside_holes(
        &self,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
    ) -> Vec<Rectangle<i32, Physical>> {
        outside_holes(self.elem.src().size, src, dst.size, self.holes, damage)
    }
}

fn outside_holes(
    full: Size<f64, Buffer>,
    src: Rectangle<f64, Buffer>,
    dst: Size<i32, Physical>,
    holes: [[f64; 4]; 2],
    damage: &[Rectangle<i32, Physical>],
) -> Vec<Rectangle<i32, Physical>> {
    let holes = holes.into_iter();
    let holes = holes.filter_map(|insets| hole(full, src, dst, insets));
    Rectangle::subtract_rects_many(damage.iter().copied(), holes)
}

/// Two rectangles that cross each other, one between the left and right corners and one between the upper and
/// lower ones. So only the thin sides and the corners are left, also for a bar that is round at both ends.
fn inside_outline(thickness: u8, radius: [u8; 4]) -> [[f64; 4]; 2] {
    // One extra pixel for the antialiased edge.
    let side = thickness as f64 + 1.0;
    let corner = thickness.max(*radius.iter().max().unwrap()) as f64 + 1.0;
    [[corner, side, corner, side], [side, corner, side, corner]]
}

/// Finds the see-through middle of the element in `dst`'s pixel coordinates.
/// `full` is the whole element's size, `src` is the part of it being drawn (all of it unless
/// it's cropped, e.g. zoomed in), and `dst` is the size it's drawn at on screen.
///
/// For example, take a 100x100 border that is 10 thick on every side. Its middle is 10..90.
/// If only its right half (50..100), (so 40 pixels of the window, and 10 pixels of border)
/// is drawn at 2x into a 100x200 `dst`, the middle covers 0..80 (2x40) of `dst`,
/// and the last 20 pixels are the right border, which still gets drawn.
fn hole(
    full: Size<f64, Buffer>,
    src: Rectangle<f64, Buffer>,
    dst: Size<i32, Physical>,
    [l, t, r, b]: [f64; 4],
) -> Option<Rectangle<i32, Physical>> {
    if src.size.w <= 0. || src.size.h <= 0. || !(l + r).is_finite() || !(t + b).is_finite() {
        return None;
    }
    let sx = dst.w as f64 / src.size.w;
    let sy = dst.h as f64 / src.size.h;
    // Round towards the inside, so the hole never eats a pixel that should be drawn.
    let x0 = (((l - src.loc.x) * sx).ceil() as i32).max(0);
    let y0 = (((t - src.loc.y) * sy).ceil() as i32).max(0);
    let x1 = (((full.w - r - src.loc.x) * sx).floor() as i32).min(dst.w);
    let y1 = (((full.h - b - src.loc.y) * sy).floor() as i32).min(dst.h);
    (x1 > x0 && y1 > y0).then(|| Rectangle::from_extremities((x0, y0), (x1, y1)))
}

impl From<PixelShaderElement> for HollowShaderElement {
    fn from(elem: PixelShaderElement) -> Self {
        Self::new(elem, [f64::INFINITY; 4])
    }
}

impl Element for HollowShaderElement {
    fn id(&self) -> &Id {
        self.elem.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.elem.current_commit()
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.elem.src()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.elem.geometry(scale)
    }
    /// Without the holes, or everything below them would be drawn again for each step of an animated glint.
    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        if commit == Some(self.current_commit()) {
            return DamageSet::default();
        }
        let all = Rectangle::from_size(self.geometry(scale).size);
        self.damage_outside_holes(self.src(), all, &[all])
            .into_iter()
            .collect()
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.elem.opaque_regions(scale)
    }
    fn alpha(&self) -> f32 {
        self.elem.alpha()
    }
    fn kind(&self) -> Kind {
        self.elem.kind()
    }
}

impl RenderElement<GlowRenderer> for HollowShaderElement {
    fn draw(
        &self,
        frame: &mut GlowFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        let damage = self.damage_outside_holes(src, dst, damage);
        if damage.is_empty() {
            return Ok(());
        }
        RenderElement::<GlowRenderer>::draw(
            &self.elem,
            frame,
            src,
            dst,
            &damage,
            opaque_regions,
            cache,
        )
    }

    fn underlying_storage(&self, renderer: &mut GlowRenderer) -> Option<UnderlyingStorage<'_>> {
        RenderElement::<GlowRenderer>::underlying_storage(&self.elem, renderer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_corners_and_sides_of_an_outline_are_drawn() {
        for (w, h, radius, scale, most) in [
            (900, 64, 32, 1, 8000),
            (1280, 720, 9, 1, 8500),
            (600, 64, 32, 2, 26000),
            (20, 20, 10, 1, 400),
        ] {
            let full = Rectangle::from_size(Size::<f64, Buffer>::from((w as f64, h as f64)));
            let dst = Size::<i32, Physical>::from((w * scale, h * scale));
            let holes = inside_outline(1, [radius; 4]);
            let drawn = outside_holes(full.size, full, dst, holes, &[Rectangle::from_size(dst)]);

            let pixels: i32 = drawn.iter().map(|part| part.size.w * part.size.h).sum();
            assert!(pixels <= most, "{pixels} of {}", dst.w * dst.h);
            // where the line is, seen from the middle of each pixel
            for (x, y) in (0..dst.w).flat_map(|x| (0..dst.h).map(move |y| (x, y))) {
                let (w, h, r) = (w as f64, h as f64, radius as f64);
                let (px, py) = (
                    (x as f64 + 0.5) / scale as f64,
                    (y as f64 + 0.5) / scale as f64,
                );
                let dx = (px - w / 2.0).abs() - (w / 2.0 - r);
                let dy = (py - h / 2.0).abs() - (h / 2.0 - r);
                let depth = r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0);
                let line = (-0.5..=1.5).contains(&depth);
                assert!(
                    !line || drawn.iter().any(|part| part.contains((x, y))),
                    "{x} {y}"
                );
            }
        }
    }
}
