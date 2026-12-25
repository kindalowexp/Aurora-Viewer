//! A drawn alpha as what Second Life keeps: a texture for each part of the
//! body painted, whose alpha channel says how much of the body shows there,
//! and the alpha layer that holds them.

use super::canvas::{Canvas, Mask, SIZE};
use super::surface::Region;
use aurora_assets::wearable::Wearable;
use aurora_net::inventory::upload::Permissions;
use uuid::Uuid;

/// An alpha layer (LLWearableType::WT_ALPHA).
pub const KIND: u8 = 13;
/// The longest name an item takes (DB_INV_ITEM_NAME_STR_LEN).
const NAME: usize = 63;

/// The parts of the body painted, in the order they are sent.
pub fn painted(canvas: &Canvas) -> Vec<Region> {
    Region::ALL.into_iter().filter(|region| canvas.painted(*region)).collect()
}

/// White, see-through where the body is hidden: RGBA, top row first.
pub fn pixels(mask: &Mask) -> Vec<u8> {
    mask.iter().flat_map(|hidden| [255, 255, 255, 255 - hidden]).collect()
}

/// The texture to upload. Lossless: an edge must not ring.
pub fn texture(mask: &Mask) -> Result<Vec<u8>, String> {
    let edge = SIZE as u32;
    aurora_assets::j2k::encode_texture_j2k(edge, edge, 4, &pixels(mask), true).map_err(|error| error.to_string())
}

/// The alpha layer's asset with its textures.
pub fn layer(name: &str, owner: Uuid, rights: Permissions, textures: &[(Region, Uuid)]) -> Result<Vec<u8>, String> {
    let base = crate::world::inventory::wearable::create_with_permissions(KIND, name, owner, rights)?;
    let mut layer = Wearable::parse(&base).map_err(|error| error.to_string())?;
    for (region, texture) in textures {
        layer.textures.insert(region.slot(), *texture);
    }
    layer.encode(name).map_err(|error| error.to_string())
}

/// A name Second Life keeps as it is: plain characters, not too long.
pub fn clean_name(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| if c.is_ascii_graphic() && c != '|' { c } else { ' ' })
        .collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    plain.chars().take(NAME).collect::<String>().trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::super::canvas::Brush;
    use super::super::surface::{Surface, Tri};
    use super::*;
    use glam::{Vec2, Vec3};

    fn drawn() -> Canvas {
        let flat = Surface::of_triangles(vec![Tri {
            region: Region::Upper,
            at: [Vec3::ZERO, Vec3::Y, Vec3::Z],
            normal: [Vec3::X; 3],
            uv: [Vec2::ZERO, Vec2::X, Vec2::Y],
        }]);
        let mut canvas = Canvas::default();
        canvas.begin(Brush::default());
        canvas.paint(&flat, Vec3::new(0.0, 0.3, 0.3), Vec3::X);
        canvas.end();
        canvas
    }

    #[test]
    fn only_the_painted_parts_are_sent() {
        let canvas = drawn();
        assert_eq!(painted(&canvas), [Region::Upper]);
        assert!(painted(&Canvas::default()).is_empty());
    }

    #[test]
    fn the_texture_comes_back_as_it_was_painted() {
        let canvas = drawn();
        let mask = canvas.mask(Region::Upper).expect("painted");
        let sent = texture(mask).expect("encoded");
        let back = aurora_assets::j2k::decode_j2k(&sent, 0).expect("decoded");
        assert_eq!((back.width, back.height, back.components), (SIZE as u32, SIZE as u32, 4));
        assert_eq!(back.data, pixels(mask));
        assert!(sent.len() < 200_000, "a small texture: {}", sent.len());
    }

    #[test]
    fn the_layer_hides_only_what_was_painted() {
        let rights = Permissions {
            next_owner: 0,
            group: 0,
            everyone: 0,
        };
        let (owner, texture) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let data = layer("Tilda alpha", owner, rights, &[(Region::Lower, texture)]).expect("made");
        let layer = Wearable::parse(&data).expect("read back");
        assert_eq!(layer.kind, KIND);
        assert_eq!(layer.textures.get(&Region::Lower.slot()), Some(&texture));
        for other in [Region::Head, Region::Upper] {
            // plain white: it hides nothing
            assert_eq!(layer.textures.get(&other.slot()), Some(&aurora_prim::te::BLANK_TEXTURE));
        }
    }

    #[test]
    fn a_name_is_one_second_life_keeps() {
        assert_eq!(clean_name("  Tilda | Dress\t♥ alpha "), "Tilda Dress alpha");
        assert_eq!(clean_name(&"a".repeat(80)).len(), NAME);
    }
}
