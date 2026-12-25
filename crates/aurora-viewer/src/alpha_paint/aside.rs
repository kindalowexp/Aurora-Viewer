//! What the avatar wears set aside while an alpha is drawn, on this viewer
//! only: nothing is taken off. The body stays (every worn object that shows
//! the head's, the upper or the lower body's baked texture), the rest goes
//! as asked (`Clothes`), `snapshot::isolate::object_view` leaving it out of
//! the picture and out of the way of the brush.

use super::surface::Region;
use crate::scene::avatar::bake_slot_for;
use crate::world::World;
use std::collections::HashSet;
use uuid::Uuid;

/// What stays in sight beside the body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clothes {
    /// All that is worn: skin that comes through shows.
    #[default]
    All,
    /// The piece the alpha is drawn for, alone.
    Piece,
    /// None: the whole body can be painted.
    None,
}

/// Whether a worn object or a part of it shows the skin.
fn shows_skin(world: &World, root: usize) -> bool {
    let mut stack = vec![root];
    while let Some(index) = stack.pop() {
        let Some(object) = world.objects.get(index) else {
            continue;
        };
        let skin = |texture: &Uuid| bake_slot_for(texture).is_some_and(|(te, _)| Region::of_bake(te).is_some());
        if object.te.as_ref().is_some_and(|te| te.faces.iter().any(|face| skin(&face.texture))) {
            return true;
        }
        stack.extend(world.objects.children_of(&object.key));
    }
    false
}

/// The worn objects (their roots) to leave out; `piece`: the items of the
/// card the alpha is drawn for.
pub fn aside(world: &World, clothes: Clothes, piece: &[Uuid]) -> HashSet<Uuid> {
    let mut out = HashSet::new();
    if clothes == Clothes::All {
        return out;
    }
    let Some(me) = world.objects.index_of_uuid(&world.agent_id).and_then(|i| world.objects.get(i)) else {
        return out;
    };
    for &index in world.objects.children_of(&me.key) {
        let Some(object) = world.objects.get(index) else {
            continue;
        };
        let point = object.attachment_point();
        // (a HUD is no part of the picture)
        if point == 0 || (31..=38).contains(&point) {
            continue;
        }
        let asked = clothes == Clothes::Piece && object.attachment_item_id().is_some_and(|item| piece.contains(&item));
        if !asked && !shows_skin(world, index) {
            out.insert(object.full_id);
        }
    }
    out
}

/// Whether the object at `index` belongs to a worn object set aside.
pub fn is_aside(world: &World, mut index: usize) -> bool {
    if world.worn_aside().is_empty() {
        return false;
    }
    for _ in 0..64 {
        let Some(object) = world.objects.get(index) else {
            return false;
        };
        if world.worn_aside().contains(&object.full_id) {
            return true;
        }
        let Some(parent) = world.objects.parent_of(object) else {
            return false;
        };
        index = parent;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::isolate::{View, object_view};

    /// The demo avatar with its HUDs, a piece on the chest and a body part
    /// on the skull that shows the skin of the upper body.
    fn world() -> World {
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        let (piece, mut body) = (crate::demo::hud::object(1, false), crate::demo::hud::object(2, false));
        let skin = crate::scene::avatar::BAKES
            .iter()
            .find(|(_, name, _)| *name == "upper")
            .map(|(.., id)| *id)
            .expect("the upper bake");
        for face in &mut std::sync::Arc::make_mut(body.texture_entry.as_mut().expect("faces")).faces {
            face.texture = skin;
        }
        let mut worn = Some([piece, body]);
        for mut event in crate::demo::events().into_iter().chain(crate::demo::hud::events()) {
            if let aurora_net::NetEvent::ObjectUpdates { objects, .. } = &mut event
                && objects.iter().any(|o| o.state == 31u8.rotate_left(4))
            {
                objects.extend(worn.take().into_iter().flatten());
            }
            world.apply(event);
        }
        world
    }

    fn worn(world: &World) -> Vec<usize> {
        let me = world.objects.index_of_uuid(&world.agent_id).expect("the avatar");
        let key = world.objects.get(me).expect("the avatar").key;
        world
            .objects
            .children_of(&key)
            .iter()
            .copied()
            .filter(|i| {
                world
                    .objects
                    .get(*i)
                    .is_some_and(|o| o.attachment_point() != 0 && !(31..=38).contains(&o.attachment_point()))
            })
            .collect()
    }

    #[test]
    fn clothes_step_aside_and_the_body_stays() {
        let mut world = world();
        let all = worn(&world);
        assert!(!all.is_empty(), "the demo avatar wears something");
        assert!(aside(&world, Clothes::All, &[]).is_empty());
        let out = aside(&world, Clothes::None, &[]);
        for index in &all {
            let id = world.objects.get(*index).expect("worn").full_id;
            assert_eq!(out.contains(&id), !shows_skin(&world, *index), "{id}");
        }
        assert_eq!(
            (all.len(), out.len()),
            (2, 1),
            "the piece alone steps aside, the body and the HUDs stay"
        );
        let version = world.photo_isolation.version;
        world.set_worn_aside(out.clone());
        assert_ne!(world.photo_isolation.version, version, "the scene looks again");
        let me = world.objects.index_of_uuid(&world.agent_id).expect("the avatar");
        assert_eq!(object_view(&world, me), View::Drawn);
        for index in all {
            let id = world.objects.get(index).expect("worn").full_id;
            let expected = if out.contains(&id) { View::Gone } else { View::Drawn };
            assert_eq!(object_view(&world, index), expected, "{id}");
        }
        world.set_worn_aside(HashSet::new());
        assert!(world.objects.iter().all(|(i, _)| object_view(&world, i) == View::Drawn), "all back");
    }
}
