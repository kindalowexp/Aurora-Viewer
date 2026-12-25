//! The body an alpha is painted on, as a surface in space: the head, the
//! upper and the lower body of the system avatar in its default pose. A body
//! that shows the baked layers lays its texture out like these three, so a
//! point of the texture has a place on them whatever body is worn, and a
//! brush can be a ball in space instead of a disc on the texture. It keeps
//! its size, goes on over the seams (waist, neck) and finds the same spot on
//! the other side.
//!
//! The left and right arm, hand and foot lie on one spot of the texture
//! (Second Life's layout): what is painted on one is on both.

use crate::scene::avatar::AvatarPart;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// A texture of the body, by its place in an alpha layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    Head,
    Upper,
    Lower,
}

impl Region {
    pub const ALL: [Region; 3] = [Region::Head, Region::Upper, Region::Lower];

    /// Its baked texture's entry (`scene::avatar::BAKES`).
    pub fn bake(self) -> usize {
        match self {
            Region::Head => 8,
            Region::Upper => 9,
            Region::Lower => 10,
        }
    }

    /// The slot of an alpha layer that hides it (TEX_HEAD_ALPHA,
    /// TEX_UPPER_ALPHA, TEX_LOWER_ALPHA; `wearable_editor::slots`).
    pub fn slot(self) -> u32 {
        match self {
            Region::Lower => 21,
            Region::Upper => 22,
            Region::Head => 23,
        }
    }

    pub fn of_bake(te: usize) -> Option<Region> {
        Self::ALL.into_iter().find(|region| region.bake() == te)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A triangle of the body, on its texture and in space.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub region: Region,
    pub at: [Vec3; 3],
    pub normal: [Vec3; 3],
    pub uv: [Vec2; 3],
}

/// The edge (m) of a cell of the search grid.
const CELL: f32 = 0.05;
/// How far (in texture widths) beside every triangle a point still counts
/// as on the nearest: a body's own seams run a little beside these.
const NEAR_UV: f32 = 0.03;

pub struct Surface {
    tris: Vec<Tri>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

fn cell(p: Vec3) -> [i32; 3] {
    (p / CELL).floor().as_ivec3().to_array()
}

impl Surface {
    pub fn new(parts: &[AvatarPart]) -> Self {
        let mut tris = Vec::new();
        for part in parts {
            let region = match part.name {
                "head" => Region::Head,
                "upper" => Region::Upper,
                "lower" => Region::Lower,
                _ => continue,
            };
            for corners in part.indices.as_chunks::<3>().0 {
                let vertex = corners.map(|i| part.vertices.get(usize::from(i)));
                let [Some(a), Some(b), Some(c)] = vertex else {
                    continue;
                };
                let normal = corners.map(|i| part.normals.get(usize::from(i)).copied().unwrap_or(Vec3::Z));
                tris.push(Tri {
                    region,
                    at: [a, b, c].map(|v| Vec3::from_array(v.pos)),
                    normal,
                    uv: [a, b, c].map(|v| Vec2::from_array(v.uv)),
                });
            }
        }
        Self::of_triangles(tris)
    }

    pub(super) fn of_triangles(tris: Vec<Tri>) -> Self {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, tri) in tris.iter().enumerate() {
            let low = cell(tri.at[0].min(tri.at[1]).min(tri.at[2]));
            let high = cell(tri.at[0].max(tri.at[1]).max(tri.at[2]));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        cells.entry([x, y, z]).or_default().push(i as u32);
                    }
                }
            }
        }
        Self { tris, cells }
    }

    #[cfg(test)]
    pub fn triangles(&self) -> &[Tri] {
        &self.tris
    }

    /// Where on the body a point of a texture lies, and which way the skin
    /// faces there. Of two sides that share the spot, the left one.
    pub fn at(&self, region: Region, uv: Vec2) -> Option<(Vec3, Vec3)> {
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        for tri in self.tris.iter().filter(|tri| tri.region == region) {
            let Some((weights, off)) = on_triangle(uv, tri.uv) else {
                continue;
            };
            let mix = |of: [Vec3; 3]| of[0] * weights.x + of[1] * weights.y + of[2] * weights.z;
            let (point, normal) = (mix(tri.at), mix(tri.normal));
            let nearer = best.is_none_or(|(d, p, _)| off < d - 1e-6 || (off < d + 1e-6 && point.y > p.y));
            if off <= NEAR_UV && nearer {
                best = Some((off, point, normal));
            }
        }
        best.map(|(_, point, normal)| (point, normal.normalize_or_zero()))
    }

    /// The triangles within `radius` of the way from `a` to `b`, and some
    /// around them, each once.
    pub fn near(&self, a: Vec3, b: Vec3, radius: f32) -> Vec<&Tri> {
        let reach = Vec3::splat(radius);
        let (low, high) = (cell(a.min(b) - reach), cell(a.max(b) + reach));
        let mut found: Vec<u32> = Vec::new();
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    found.extend(self.cells.get(&[x, y, z]).into_iter().flatten());
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found.into_iter().filter_map(|i| self.tris.get(i as usize)).collect()
    }
}

/// The weights of a triangle's corners at `p`, or at the point of it nearest
/// to `p`, and how far `p` is from it (0 inside). `None` for one without an
/// area.
pub(super) fn on_triangle(p: Vec2, tri: [Vec2; 3]) -> Option<(Vec3, f32)> {
    let [a, b, c] = tri;
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-12 {
        return None;
    }
    let weights = Vec3::new((b - p).perp_dot(c - p), (c - p).perp_dot(a - p), (a - p).perp_dot(b - p)) / area;
    if weights.min_element() >= 0.0 {
        return Some((weights, 0.0));
    }
    let edge = |from: usize, to: usize| {
        let along = tri[to] - tri[from];
        let t = ((p - tri[from]).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let mut weights = Vec3::ZERO;
        weights[from] = 1.0 - t;
        weights[to] = t;
        (weights, p.distance(tri[from] + along * t))
    };
    [edge(0, 1), edge(1, 2), edge(2, 0)].into_iter().min_by(|x, y| x.1.total_cmp(&y.1))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The system avatar, as the drawing reads it.
    pub fn body() -> Surface {
        Surface::new(&crate::scene::avatar::AvatarLibrary::load().parts)
    }

    #[test]
    fn a_point_of_the_texture_is_found_on_the_body() {
        let body = body();
        let middle = |region| {
            let points: Vec<Vec3> = body.triangles().iter().filter(|t| t.region == region).map(|t| t.at[0]).collect();
            assert!(!points.is_empty(), "{region:?}");
            points.iter().sum::<Vec3>() / points.len() as f32
        };
        let [head, upper, lower] = Region::ALL.map(middle);
        assert!(head.z > upper.z && upper.z > lower.z);
        for tri in body.triangles().iter().step_by(97) {
            let uv = (tri.uv[0] + tri.uv[1] + tri.uv[2]) / 3.0;
            let place = (tri.at[0] + tri.at[1] + tri.at[2]) / 3.0;
            let Some((found, normal)) = body.at(tri.region, uv) else {
                panic!("{:?} {uv} is on no triangle", tri.region);
            };
            assert!(normal.is_normalized());
            // on the same spot, or on its twin on the other side
            let twin = Vec3::new(place.x, -place.y, place.z);
            assert!(
                found.distance(place).min(found.distance(twin)) < 0.02,
                "{:?} {uv}: {found} for {place}",
                tri.region
            );
        }
    }

    #[test]
    fn a_point_beside_a_triangle_takes_its_nearest_edge() {
        let tri = [Vec2::ZERO, Vec2::X, Vec2::Y];
        let (inside, off) = on_triangle(Vec2::new(0.25, 0.25), tri).unwrap();
        assert_eq!((inside, off), (Vec3::new(0.5, 0.25, 0.25), 0.0));
        let (edge, off) = on_triangle(Vec2::new(0.5, -0.1), tri).unwrap();
        assert!((off - 0.1).abs() < 1e-6 && edge.distance(Vec3::new(0.5, 0.5, 0.0)) < 1e-6);
        assert!(on_triangle(Vec2::ZERO, [Vec2::ZERO; 3]).is_none());
    }
}
