//! What is hidden of the body, painted: one mask per texture of the body
//! (`Region`), a brush that paints on the surface (`Surface`) and undo.
//! Pure pixels; what the avatar shows of them is `show`'s.

use super::surface::{Region, Surface, Tri, on_triangle};
use glam::{Vec2, Vec3};
use rayon::prelude::*;

/// The edge of a mask in pixels: a texture of 1024 costs the small upload
/// fee, one more pixel the large one.
pub const SIZE: usize = 1024;
/// Texels painted beside a triangle's edge too, so that no line of skin
/// stays along a seam of the texture.
const BLEED: f32 = 2.0;
/// How far a point's skin may turn away from the brush's and still be
/// painted: not the other thigh, nor the back of a wrist.
const FACING: f32 = 0.1;
/// A pointer that jumped farther than that (m) starts anew: a line through
/// the air would paint what it passes.
const JUMP: f32 = 0.35;
/// The most strokes Undo goes back.
const STEPS: usize = 60;

/// Hidden from 0 (shown) to 255, top row first like a picture.
pub type Mask = Vec<u8>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    /// Its reach on the skin (m).
    pub radius: f32,
    /// How much of it is full strength, 0 to 1; the rest fades out.
    pub hard: f32,
    pub erase: bool,
    /// The other side of the body too.
    pub both_sides: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            radius: 0.03,
            hard: 0.8,
            erase: false,
            both_sides: false,
        }
    }
}

/// A rectangle of a mask, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub const ALL: Rect = Rect {
        x: 0,
        y: 0,
        w: SIZE,
        h: SIZE,
    };

    pub fn join(self, other: Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }

    pub fn rows(self) -> impl Iterator<Item = std::ops::Range<usize>> {
        (self.y..self.y + self.h).map(move |y| y * SIZE + self.x..y * SIZE + self.x + self.w)
    }

    /// `rows` for several threads.
    pub fn rows_par(self) -> impl IndexedParallelIterator<Item = std::ops::Range<usize>> {
        (self.y..self.y + self.h)
            .into_par_iter()
            .map(move |y| y * SIZE + self.x..y * SIZE + self.x + self.w)
    }
}

/// What a stroke covered so far of a texture, over what was there before.
struct Covered {
    before: Mask,
    cover: Mask,
    rect: Option<Rect>,
}

struct Stroke {
    brush: Brush,
    last: Option<(Vec3, Vec3)>,
    regions: [Option<Covered>; 3],
}

/// The pixels a stroke (or "Clear") changed, as they were.
struct Step(Vec<(Region, Rect, Mask)>);

#[derive(Default)]
pub struct Canvas {
    masks: [Option<Mask>; 3],
    stroke: Option<Stroke>,
    undo: Vec<Step>,
    redo: Vec<Step>,
}

fn cut(mask: &Mask, rect: Rect) -> Mask {
    rect.rows().flat_map(|row| mask[row].iter().copied()).collect()
}

impl Canvas {
    pub fn mask(&self, region: Region) -> Option<&Mask> {
        self.masks[region.index()].as_ref()
    }

    /// Whether anything of a texture is hidden.
    pub fn painted(&self, region: Region) -> bool {
        self.mask(region).is_some_and(|mask| mask.iter().any(|v| *v > 0))
    }

    pub fn can_undo(&self) -> bool {
        self.stroke.is_none() && !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        self.stroke.is_none() && !self.redo.is_empty()
    }

    /// A stroke is under way.
    pub fn stroking(&self) -> bool {
        self.stroke.is_some()
    }

    pub fn begin(&mut self, brush: Brush) {
        self.end();
        self.stroke = Some(Stroke {
            brush,
            last: None,
            regions: Default::default(),
        });
    }

    /// The pointer of the stroke on the skin at `point`, which faces
    /// `normal`: paints from where it was last. What changed.
    pub fn paint(&mut self, surface: &Surface, point: Vec3, normal: Vec3) -> Vec<(Region, Rect)> {
        let Some(stroke) = &mut self.stroke else {
            return Vec::new();
        };
        let from = stroke.last.filter(|(p, n)| p.distance(point) <= JUMP && n.dot(normal) > FACING);
        let (from, _) = from.unwrap_or((point, normal));
        stroke.last = Some((point, normal));
        let brush = stroke.brush;
        let mut ways = vec![(from, point, normal)];
        if brush.both_sides {
            let over = |v: Vec3| Vec3::new(v.x, -v.y, v.z);
            ways.push((over(from), over(point), over(normal)));
        }
        let mut changed: Vec<(Region, Rect)> = Vec::new();
        for (from, to, normal) in ways {
            for (region, rect, cover) in dab(surface, brush, from, to, normal) {
                let mask = self.masks[region.index()].get_or_insert_with(|| vec![0; SIZE * SIZE]);
                let own = stroke.regions[region.index()].get_or_insert_with(|| Covered {
                    before: mask.clone(),
                    cover: vec![0; SIZE * SIZE],
                    rect: None,
                });
                own.rect = Some(own.rect.map_or(rect, |r| r.join(rect)));
                for (row, new) in rect.rows().zip(cover.chunks_exact(rect.w)) {
                    for (i, new) in row.zip(new) {
                        let cover = own.cover[i].max(*new);
                        own.cover[i] = cover;
                        mask[i] = blend(own.before[i], cover, brush.erase);
                    }
                }
                match changed.iter_mut().find(|(r, _)| *r == region) {
                    Some((_, all)) => *all = all.join(rect),
                    None => changed.push((region, rect)),
                }
            }
        }
        changed
    }

    /// The button is up: the stroke is one step to undo.
    pub fn end(&mut self) {
        let Some(stroke) = self.stroke.take() else {
            return;
        };
        let mut step = Vec::new();
        for (region, own) in Region::ALL.into_iter().zip(stroke.regions) {
            if let Some(Covered {
                before, rect: Some(rect), ..
            }) = own
            {
                step.push((region, rect, cut(&before, rect)));
            }
        }
        self.done(step);
    }

    /// Everything shown again, as one step.
    pub fn clear(&mut self) -> Vec<(Region, Rect)> {
        self.end();
        let painted: Vec<Region> = Region::ALL.into_iter().filter(|region| self.painted(*region)).collect();
        let mut step = Vec::new();
        for region in &painted {
            if let Some(mask) = self.masks[region.index()].take() {
                step.push((*region, Rect::ALL, mask));
            }
        }
        self.done(step);
        painted.into_iter().map(|region| (region, Rect::ALL)).collect()
    }

    fn done(&mut self, step: Vec<(Region, Rect, Mask)>) {
        if step.is_empty() {
            return;
        }
        self.redo.clear();
        self.undo.push(Step(step));
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self) -> Vec<(Region, Rect)> {
        self.end();
        let Some(step) = self.undo.pop() else {
            return Vec::new();
        };
        let (back, changed) = self.put(step);
        self.redo.push(back);
        changed
    }

    pub fn redo(&mut self) -> Vec<(Region, Rect)> {
        self.end();
        let Some(step) = self.redo.pop() else {
            return Vec::new();
        };
        let (back, changed) = self.put(step);
        self.undo.push(back);
        changed
    }

    /// Puts a step's pixels back; the step that takes them away again.
    fn put(&mut self, step: Step) -> (Step, Vec<(Region, Rect)>) {
        let mut back = Vec::new();
        let mut changed = Vec::new();
        for (region, rect, pixels) in step.0 {
            let mask = self.masks[region.index()].get_or_insert_with(|| vec![0; SIZE * SIZE]);
            back.push((region, rect, cut(mask, rect)));
            for (row, from) in rect.rows().zip(pixels.chunks_exact(rect.w)) {
                mask[row].copy_from_slice(from);
            }
            changed.push((region, rect));
        }
        (Step(back), changed)
    }
}

fn blend(before: u8, cover: u8, erase: bool) -> u8 {
    let (before, cover) = (u32::from(before), u32::from(cover));
    let target = if erase { 0 } else { 255 };
    ((before * (255 - cover) + target * cover + 127) / 255) as u8
}

/// One move of the brush, from `from` to `to`: how much it covers, texture
/// by texture.
fn dab(surface: &Surface, brush: Brush, from: Vec3, to: Vec3, normal: Vec3) -> Vec<(Region, Rect, Mask)> {
    let tris = surface.near(from, to, brush.radius);
    let mut out = Vec::new();
    for region in Region::ALL {
        let tris: Vec<(&Tri, Rect)> = tris
            .iter()
            .filter(|tri| tri.region == region)
            .filter_map(|tri| Some((*tri, bounds(tri.uv)?)))
            .collect();
        let Some(rect) = tris.iter().map(|(_, rect)| *rect).reduce(Rect::join) else {
            continue;
        };
        let mut cover = vec![0; rect.w * rect.h];
        cover.par_chunks_exact_mut(rect.w).enumerate().for_each(|(row, line)| {
            let y = rect.y + row;
            for (tri, own) in tris.iter().filter(|(_, own)| (own.y..own.y + own.h).contains(&y)) {
                for x in own.x..own.x + own.w {
                    let pixel = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let Some((weights, off)) = on_triangle(pixel, tri.uv.map(on_pixels)) else {
                        break;
                    };
                    if off > BLEED {
                        continue;
                    }
                    let mix = |of: [Vec3; 3]| of[0] * weights.x + of[1] * weights.y + of[2] * weights.z;
                    if mix(tri.normal).normalize_or_zero().dot(normal) <= FACING {
                        continue;
                    }
                    let value = strength(brush, to_way(mix(tri.at), from, to));
                    let slot = &mut line[x - rect.x];
                    *slot = (*slot).max(value);
                }
            }
        });
        if cover.iter().any(|v| *v > 0) {
            out.push((region, rect, cover));
        }
    }
    out
}

/// A point of the texture (v up) in the pixels of a mask (top row first).
pub(super) fn on_pixels(uv: Vec2) -> Vec2 {
    Vec2::new(uv.x, 1.0 - uv.y) * SIZE as f32
}

fn bounds(uv: [Vec2; 3]) -> Option<Rect> {
    let [a, b, c] = uv.map(on_pixels);
    let edge = Vec2::splat(SIZE as f32);
    let low = (a.min(b).min(c) - BLEED).floor().clamp(Vec2::ZERO, edge).as_uvec2();
    let high = (a.max(b).max(c) + BLEED).ceil().clamp(Vec2::ZERO, edge).as_uvec2();
    (high.x > low.x && high.y > low.y).then(|| Rect {
        x: low.x as usize,
        y: low.y as usize,
        w: (high.x - low.x) as usize,
        h: (high.y - low.y) as usize,
    })
}

/// How far `p` is from the way `a` to `b`.
fn to_way(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + along * t)
}

fn strength(brush: Brush, distance: f32) -> u8 {
    let full = brush.radius * brush.hard.clamp(0.0, 1.0);
    // never sharper than a pixel or so: a stair-stepped edge shows on skin
    let fade = (brush.radius - full).max(0.001);
    let t = ((brush.radius - distance) / fade).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::super::surface::tests::body;
    use super::*;

    /// A sheet of skin half a metre wide, seen from the front, the whole
    /// texture of the upper body on it.
    fn sheet() -> Surface {
        let corner = |u: f32, v: f32| (Vec3::new(0.0, u * 0.5, v * 0.5), Vec2::new(u, v));
        let tri = |corners: [(Vec3, Vec2); 3]| Tri {
            region: Region::Upper,
            at: corners.map(|c| c.0),
            normal: [Vec3::X; 3],
            uv: corners.map(|c| c.1),
        };
        let [a, b, c, d] = [corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)];
        Surface::of_triangles(vec![tri([a, b, c]), tri([a, c, d])])
    }

    fn brush() -> Brush {
        Brush {
            radius: 0.05,
            hard: 0.5,
            erase: false,
            both_sides: false,
        }
    }

    fn hidden(canvas: &Canvas, region: Region, uv: Vec2) -> u8 {
        let at = on_pixels(uv).as_uvec2();
        canvas
            .mask(region)
            .map_or(0, |mask| mask[(at.y as usize).min(SIZE - 1) * SIZE + (at.x as usize).min(SIZE - 1)])
    }

    #[test]
    fn a_stroke_hides_what_it_goes_over_and_undo_shows_it_again() {
        let (sheet, mut canvas) = (sheet(), Canvas::default());
        let uv = Vec2::new;
        canvas.begin(brush());
        for u in [0.2, 0.3, 0.4] {
            let (point, normal) = sheet.at(Region::Upper, uv(u, 0.8)).unwrap();
            assert!(!canvas.paint(&sheet, point, normal).is_empty());
        }
        canvas.end();
        // between the points too, near the top of the texture, not the bottom
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.25, 0.8)), 255);
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.25, 0.2)), 0);
        // the soft edge: 0.75 of the way out
        let edge = hidden(&canvas, Region::Upper, uv(0.3, 0.8 + 0.075));
        assert!((1..255).contains(&edge), "{edge}");
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.3, 0.93)), 0);
        assert!(canvas.painted(Region::Upper) && !canvas.painted(Region::Head));

        // the eraser, then both steps back and forward
        canvas.begin(Brush { erase: true, ..brush() });
        let (point, normal) = sheet.at(Region::Upper, uv(0.2, 0.8)).unwrap();
        canvas.paint(&sheet, point, normal);
        canvas.end();
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.2, 0.8)), 0);
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.4, 0.8)), 255);
        canvas.undo();
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.2, 0.8)), 255);
        canvas.undo();
        assert!(!canvas.painted(Region::Upper) && !canvas.can_undo());
        canvas.redo();
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.2, 0.8)), 255);
        assert_eq!(canvas.clear(), vec![(Region::Upper, Rect::ALL)]);
        assert!(!canvas.painted(Region::Upper));
        canvas.undo();
        assert_eq!(hidden(&canvas, Region::Upper, uv(0.2, 0.8)), 255);
    }

    #[test]
    fn a_stroke_never_darkens_itself() {
        let (sheet, mut canvas) = (sheet(), Canvas::default());
        let soft = Brush { hard: 0.0, ..brush() };
        canvas.begin(soft);
        let (point, normal) = sheet.at(Region::Upper, Vec2::splat(0.5)).unwrap();
        canvas.paint(&sheet, point, normal);
        let once = hidden(&canvas, Region::Upper, Vec2::new(0.55, 0.5));
        for _ in 0..5 {
            canvas.paint(&sheet, point, normal);
        }
        assert_eq!(hidden(&canvas, Region::Upper, Vec2::new(0.55, 0.5)), once);
    }

    /// The chest of the real body, a little left of its middle.
    fn chest(body: &Surface) -> (Vec3, Vec3, Vec2) {
        body.triangles()
            .iter()
            .filter(|tri| tri.region == Region::Upper)
            .map(|tri| {
                let mean = |of: [Vec3; 3]| (of[0] + of[1] + of[2]) / 3.0;
                (
                    mean(tri.at),
                    mean(tri.normal).normalize_or_zero(),
                    (tri.uv[0] + tri.uv[1] + tri.uv[2]) / 3.0,
                )
            })
            .filter(|(at, normal, _)| normal.x > 0.7 && (0.05..0.1).contains(&at.y))
            .max_by(|a, b| a.0.z.total_cmp(&b.0.z))
            .expect("a chest")
    }

    #[test]
    fn both_sides_are_painted_only_when_asked() {
        let body = body();
        let (point, normal, uv) = chest(&body);
        let other = body
            .triangles()
            .iter()
            .filter(|tri| tri.region == Region::Upper)
            .min_by(|a, b| {
                let twin = Vec3::new(point.x, -point.y, point.z);
                let far = |tri: &Tri| ((tri.at[0] + tri.at[1] + tri.at[2]) / 3.0).distance(twin);
                far(a).total_cmp(&far(b))
            })
            .map(|tri| (tri.uv[0] + tri.uv[1] + tri.uv[2]) / 3.0)
            .unwrap();
        for both_sides in [false, true] {
            let mut canvas = Canvas::default();
            canvas.begin(Brush {
                radius: 0.03,
                both_sides,
                ..brush()
            });
            canvas.paint(&body, point, normal);
            assert_eq!(hidden(&canvas, Region::Upper, uv), 255);
            assert_eq!(hidden(&canvas, Region::Upper, other) > 0, both_sides);
        }
    }

    #[test]
    fn a_stroke_goes_on_over_the_waist() {
        let body = body();
        // the lowest belly of the upper texture
        let (point, normal) = body
            .triangles()
            .iter()
            .filter(|tri| tri.region == Region::Upper)
            .map(|tri| (tri.at[0], tri.normal[0].normalize_or_zero()))
            .filter(|(at, normal)| normal.x > 0.7 && at.y.abs() < 0.05)
            .min_by(|a, b| a.0.z.total_cmp(&b.0.z))
            .expect("a belly");
        let mut canvas = Canvas::default();
        canvas.begin(Brush { radius: 0.06, ..brush() });
        canvas.paint(&body, point, normal);
        assert!(canvas.painted(Region::Upper) && canvas.painted(Region::Lower));
        assert!(!canvas.painted(Region::Head));
    }
}
