//! Base outfits: saved looks the user marks as bases ("Human", "Anime"…),
//! switched to from the Body place. Aurora's own: none of the reference
//! viewers has them.
//!
//! A base is what its look holds on the Body (base) place, as the board
//! reads it (`board::place_of`): the mesh head and body, the shape, skin,
//! eyes and hair base, the skin and tattoo layers, hands and feet, and the
//! ears and lashes made for that head (`settle::base_place`). Its HUDs
//! come along, as with "Wear only its body" (`Worn::wear_look` on the
//! body). Switching swaps only that: the new base goes on, the head and the
//! body worn give way to its own, and what another base brought on the
//! Body place or as a HUD comes off; hair, clothes, jewellery and
//! everything no base holds stay. A base may bring an AO set along, kept by
//! its name in the AO window.
//!
//! The marks live in the Studio's own file (`Data::bases`), never in the
//! looks' names or descriptions (AGENTS.md, "No data of our own in shared
//! places"). The file cannot see the inventory: a mark whose look is gone
//! stays in it and is left out of the list.

use super::board::{self, Change, Place, Refusal, Worn};
use super::{Data, ItemInfo, WornItem, base, clip_name, dedup_by_id, settle};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

/// The most looks marked as bases.
pub const MAX_BASES: usize = 50;

/// A saved look marked as a base.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseLook {
    /// The look's outfit folder in My Outfits.
    pub look: Uuid,
    /// The AO set that plays with it, by its name in the AO window; none
    /// leaves the AO as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ao: Option<String>,
}

impl Data {
    /// Whether the saved look `look` is marked as a base.
    pub fn is_base(&self, look: Uuid) -> bool {
        self.bases.iter().any(|b| b.look == look)
    }

    /// Marks the saved look `look` as a base, the newest last, or no longer.
    pub fn set_base(&mut self, look: Uuid, on: bool) {
        if look.is_nil() {
            return;
        }
        if !on {
            self.bases.retain(|b| b.look != look);
        } else if !self.is_base(look) && self.bases.len() < MAX_BASES {
            self.bases.push(BaseLook { look, ao: None });
        }
    }

    /// The AO set the base `look` brings along, by name.
    pub fn base_ao(&self, look: Uuid) -> Option<&str> {
        self.bases.iter().find(|b| b.look == look).and_then(|b| b.ao.as_deref())
    }

    /// The AO set the base `look` brings along; none, or an empty name,
    /// leaves the AO as it is. A look that is no base takes none.
    pub fn set_base_ao(&mut self, look: Uuid, ao: Option<String>) {
        if let Some(base) = self.bases.iter_mut().find(|b| b.look == look) {
            base.ao = ao.map(|name| clip_name(name.trim())).filter(|name| !name.is_empty());
        }
    }

    /// The bases of a file read from disk within the limits: no nil look,
    /// each look once, at most `MAX_BASES`, the AO names cut as a name.
    pub(super) fn sanitize_bases(&mut self) {
        self.bases.retain(|b| !b.look.is_nil());
        dedup_by_id(&mut self.bases, |b| b.look);
        self.bases.truncate(MAX_BASES);
        for b in &mut self.bases {
            b.ao = b.ao.take().map(|name| clip_name(name.trim())).filter(|name| !name.is_empty());
        }
    }
}

/// The pieces of a look that make its base, in the look's order: those on
/// the Body (base) place (`settle::base_place`). `point` gives the point a
/// worn piece is on; the others go by their saved one.
pub fn pieces(data: &Data, items: &[Uuid], info: impl Fn(Uuid) -> Option<ItemInfo>, point: impl Fn(Uuid) -> Option<u8>) -> Vec<Uuid> {
    items
        .iter()
        .copied()
        .filter(|id| info(*id).is_some_and(|it| settle::base_place(data, &it, point(*id)) == Place::Body))
        .collect()
}

/// The base worn now, out of `bases` (each look with its pieces,
/// `pieces`): the one whose pieces are all worn; when several are (one
/// base holding another's pieces), the one with the most, the first of
/// them on a tie. A base without pieces is never worn.
pub fn worn_base<'a>(bases: impl IntoIterator<Item = (Uuid, &'a [Uuid])>, worn: &HashSet<Uuid>) -> Option<Uuid> {
    let mut best: Option<(Uuid, usize)> = None;
    for (look, pieces) in bases {
        if pieces.is_empty() || !pieces.iter().all(|id| worn.contains(id)) {
            continue;
        }
        if best.is_none_or(|(_, most)| pieces.len() > most) {
            best = Some((look, pieces.len()));
        }
    }
    best.map(|(look, _)| look)
}

/// What switching to the base whose look holds `to` changes, as one change:
/// its pieces and HUDs go on as "Wear only its body" wears them
/// (`Worn::wear_look`), the mesh head and body worn now give way to its
/// own, and the pieces of the Body place and the HUDs worn from `others`
/// (the items of the other bases' looks) come off unless this base holds
/// them too. Body parts are only ever replaced by the new ones, and the
/// pinned items stay. The limits are checked on the outfit without what
/// comes off, so a switch that swaps as many pieces as it brings is never
/// refused for them.
pub fn switch<F: Fn(Uuid) -> Option<ItemInfo>>(worn: &Worn<'_, F>, to: &[Uuid], others: &[Uuid]) -> Result<Change, Refusal> {
    let point = |id: Uuid| worn.worn.iter().find(|w| w.item == id).map(|w| w.point).filter(|p| *p != 0);
    let places = board::board(worn.data, worn.worn, worn.pinned, &worn.info);
    let body_now: &[Uuid] = places.get(&Place::Body).map_or(&[], Vec::as_slice);
    let huds_now: &[Uuid] = places.get(&Place::Hud).map_or(&[], Vec::as_slice);
    let now = base::base(worn.data, body_now, &worn.info, point);
    let coming = base::base(worn.data, &pieces(worn.data, to, &worn.info, point), &worn.info, point);
    let keep: HashSet<Uuid> = to.iter().copied().collect();
    let others: HashSet<Uuid> = others.iter().copied().collect();
    let mut gone: Vec<Uuid> = Vec::new();
    // the head and the body give way to the new base's, whatever look
    // they came with: two heads or two bodies never stay worn together
    if coming.head.is_some() {
        gone.extend(now.head);
    }
    if coming.body.is_some() {
        gone.extend(now.body);
    }
    let beside_now: &[Uuid] = places.get(&Place::Accessories).map_or(&[], Vec::as_slice);
    let parts_now = pieces(worn.data, beside_now, &worn.info, point);
    let theirs = body_now.iter().chain(&parts_now).chain(huds_now);
    gone.extend(theirs.copied().filter(|id| others.contains(id)));
    let mut seen = HashSet::new();
    gone.retain(|id| {
        !keep.contains(id) && !worn.pinned.contains(id) && (worn.info)(*id).is_some_and(|it| !it.is_bodypart()) && seen.insert(*id)
    });
    let rest: Vec<WornItem> = worn.worn.iter().filter(|w| !gone.contains(&w.item)).cloned().collect();
    let without = Worn {
        data: worn.data,
        worn: &rest,
        pinned: worn.pinned,
        info: &worn.info,
    };
    let mut change = without.wear_look(to, true)?;
    let more: Vec<Uuid> = change.remove.drain(..).filter(|id| !gone.contains(id)).collect();
    change.remove = gone;
    change.remove.extend(more);
    Ok(change)
}

#[cfg(test)]
mod tests {
    use super::super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, wt};
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn object(n: u128, name: &str, point: u8) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_OBJECT,
            flags_type: point,
            copy: true,
            folders: Vec::new(),
        }
    }

    fn layer(n: u128, name: &str, kind: u8) -> ItemInfo {
        ItemInfo {
            asset_type: AT_CLOTHING,
            flags_type: kind,
            ..object(n, name, 0)
        }
    }

    fn part(n: u128, name: &str, kind: u8) -> ItemInfo {
        ItemInfo {
            asset_type: AT_BODYPART,
            flags_type: kind,
            ..object(n, name, 0)
        }
    }

    /// Every item the tests know: a human base, an anime base, a system
    /// base, and pieces of no base.
    fn closet() -> Vec<ItemInfo> {
        vec![
            // the human base (look 100), with a hair that is no base piece
            part(1, "Human Shape", wt::SHAPE),
            part(2, "Human Skin", wt::SKIN),
            object(3, "LeLutka EVO X Head - Avalon", 2),
            object(4, "Maitreya Mesh Body - Lara", 10),
            object(5, "Lelutka HUD", 32),
            object(6, "Long Hair", 2),
            // pieces of no base
            layer(7, "Leather Jacket", wt::JACKET),
            part(8, "Eyes", wt::EYES),
            layer(9, "Freckles Tattoo", wt::TATTOO),
            object(10, "Silver Ring", 41),
            // the anime base (look 200): its head and body on other points
            part(11, "Anime Shape", wt::SHAPE),
            part(12, "Anime Skin", wt::SKIN),
            object(13, "Anime Head", 12),
            object(14, "Anime Body", 9),
            object(15, "Anime Feet", 7),
            // a system base (look 300): body parts only
            part(21, "Classic Shape", wt::SHAPE),
            part(22, "Classic Skin", wt::SKIN),
        ]
    }

    fn human() -> Vec<Uuid> {
        [1, 2, 3, 4, 5, 6].map(id).to_vec()
    }

    fn anime() -> Vec<Uuid> {
        [11, 12, 13, 14, 15].map(id).to_vec()
    }

    fn classic() -> Vec<Uuid> {
        [21, 22].map(id).to_vec()
    }

    /// The human base worn, with a jacket, eyes, a tattoo and a ring.
    fn worn_human(items: &[ItemInfo]) -> Vec<WornItem> {
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
            .map(id)
            .into_iter()
            .map(|item| WornItem {
                item,
                point: items.iter().find(|i| i.id == item).and_then(ItemInfo::saved_point).unwrap_or(0),
                layer: 0,
            })
            .collect()
    }

    fn lookup(items: &[ItemInfo]) -> impl Fn(Uuid) -> Option<ItemInfo> + '_ {
        move |u| items.iter().find(|i| i.id == u).cloned()
    }

    #[test]
    fn a_base_is_what_its_look_holds_on_the_body_place() {
        let items = closet();
        let data = Data::default();
        let pieces = pieces(&data, &human(), lookup(&items), |_| None);
        assert_eq!(pieces, [1, 2, 3, 4].map(id).to_vec(), "no HUD, no hair");
        assert_eq!(super::pieces(&data, &anime(), lookup(&items), |_| None), anime());
        let unknown = super::pieces(&data, &[id(99), id(7)], lookup(&items), |_| None);
        assert!(unknown.is_empty(), "an unknown item and a jacket are no base pieces");
    }

    #[test]
    fn the_worn_base_has_all_its_pieces_on() {
        let human = [1, 2, 3, 4].map(id);
        let anime = [11, 12, 13, 14, 15].map(id);
        let skin = [2].map(id);
        let worn: HashSet<Uuid> = [1, 2, 3, 4, 6, 7].map(id).into_iter().collect();
        let bases = [(id(100), &human[..]), (id(200), &anime[..])];
        assert_eq!(worn_base(bases, &worn), Some(id(100)));
        // a base whose pieces another one holds: the larger one is worn
        let bases = [(id(300), &skin[..]), (id(100), &human[..])];
        assert_eq!(worn_base(bases, &worn), Some(id(100)));
        let bases = [(id(300), &skin[..]), (id(301), &skin[..])];
        assert_eq!(worn_base(bases, &worn), Some(id(300)), "the first of two alike");
        // one piece off: no base is worn whole
        let partly: HashSet<Uuid> = [1, 2, 3].map(id).into_iter().collect();
        assert_eq!(worn_base([(id(100), &human[..])], &partly), None);
        let none: [Uuid; 0] = [];
        assert_eq!(worn_base([(id(400), &none[..])], &worn), None, "a base without pieces");
    }

    #[test]
    fn switching_swaps_the_base_and_keeps_the_rest() {
        let items = closet();
        let data = Data::default();
        let worn = worn_human(&items);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: lookup(&items),
        };
        let others: Vec<Uuid> = human().into_iter().chain(classic()).collect();
        let change = switch(&board, &anime(), &others).expect("switch");
        assert_eq!(change.wear, anime());
        // the head, the body and the human base's HUD; its body parts are
        // replaced by the anime ones, its hair stays as no base piece
        assert_eq!(change.remove, [3, 4, 5].map(id).to_vec());
        assert!(!change.kept_body);
        assert!(change.replaced.is_empty());
    }

    #[test]
    fn an_unmarked_base_gives_way_by_its_head_and_its_body() {
        let items = closet();
        let data = Data::default();
        let worn = worn_human(&items);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: lookup(&items),
        };
        let change = switch(&board, &anime(), &classic()).expect("switch");
        assert_eq!(change.remove, [3, 4].map(id).to_vec(), "the HUD of no base stays");
    }

    #[test]
    fn a_base_without_a_mesh_takes_the_other_base_off() {
        let items = closet();
        let data = Data::default();
        let worn = worn_human(&items);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: lookup(&items),
        };
        let change = switch(&board, &classic(), &human()).expect("switch");
        assert_eq!(change.wear, classic());
        assert_eq!(change.remove, [3, 4, 5].map(id).to_vec());
        // not marked: nothing tells the human head and body from the rest
        let change = switch(&board, &classic(), &[]).expect("switch");
        assert!(change.remove.is_empty());
        assert_eq!(change.wear, classic(), "the body parts replace their type");
    }

    #[test]
    fn shared_pinned_and_worn_pieces_stay() {
        let items = closet();
        let data = Data::default();
        let worn = worn_human(&items);
        // the bridge on the HUD point stays whatever base held it
        let pinned: HashSet<Uuid> = [id(5)].into_iter().collect();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: lookup(&items),
        };
        // the anime base shares the human body
        let to: Vec<Uuid> = anime().into_iter().filter(|i| *i != id(14)).chain([id(4)]).collect();
        let change = switch(&board, &to, &human()).expect("switch");
        assert_eq!(change.remove, vec![id(3)], "only the head");
        assert!(!change.wear.contains(&id(4)), "worn already");
        // the base worn switched to again changes nothing
        let again = switch(&board, &human(), &anime()).expect("switch");
        assert!(!again.changes_outfit());
    }

    #[test]
    fn the_marks_are_kept_in_order_with_their_ao_set() {
        let mut data = Data::default();
        let text = serde_json::to_string(&data).expect("json");
        assert!(!text.contains("\"bases\""), "left out of the file while empty");
        data.set_base(id(200), true);
        data.set_base(id(100), true);
        data.set_base(id(200), true);
        data.set_base(Uuid::nil(), true);
        assert_eq!(data.bases.iter().map(|b| b.look).collect::<Vec<_>>(), vec![id(200), id(100)]);
        assert!(data.is_base(id(100)) && !data.is_base(id(300)));
        data.set_base_ao(id(100), Some("  Bento Walk ".into()));
        data.set_base_ao(id(300), Some("Dance".into()));
        assert_eq!(data.base_ao(id(100)), Some("Bento Walk"));
        assert_eq!(data.base_ao(id(300)), None, "no base, no AO set");
        data.set_base_ao(id(100), Some(String::new()));
        assert_eq!(data.base_ao(id(100)), None);
        data.set_base_ao(id(200), Some("Anime AO".into()));
        let back: Data = serde_json::from_str(&serde_json::to_string(&data).expect("json")).expect("parse");
        assert_eq!(back.bases, data.bases);
        data.set_base(id(200), false);
        assert_eq!(data.bases.len(), 1);
        assert_eq!(data.base_ao(id(200)), None);
    }

    #[test]
    fn a_file_s_bases_are_brought_within_the_limits() {
        let older: Data = serde_json::from_str(r#"{"format":"aurora-outfit-studio","version":1}"#).expect("parse");
        assert!(older.bases.is_empty(), "a file from before the bases");
        let mut data = Data {
            bases: vec![
                BaseLook {
                    look: Uuid::nil(),
                    ao: None,
                },
                BaseLook {
                    look: id(1),
                    ao: Some("x".repeat(100)),
                },
                BaseLook { look: id(1), ao: None },
                BaseLook {
                    look: id(2),
                    ao: Some(" ".into()),
                },
            ],
            ..Default::default()
        };
        data.bases.extend((10..100).map(|n| BaseLook { look: id(n), ao: None }));
        data.sanitize();
        assert_eq!(data.bases.len(), MAX_BASES);
        assert_eq!(data.bases[0].look, id(1));
        assert_eq!(data.bases[0].ao.as_deref().map(str::len), Some(super::super::MAX_NAME_CHARS));
        assert_eq!(data.bases[1], BaseLook { look: id(2), ao: None });
    }

    #[test]
    fn the_ears_made_for_a_head_belong_to_its_base() {
        let items = [
            object(1, "Vela Head [Lelutka]", 2),
            object(2, "Vela Elf Ears [Lelutka]", 12),
            object(3, "Mira Cat Ears", 13),
            object(11, "Juniper Head [Genus]", 2),
            object(12, "Juniper Lashes [Genus]", 14),
        ];
        let data = Data::default();
        let (first, second) = ([1, 2, 3].map(id), [11, 12].map(id));
        assert_eq!(pieces(&data, &first, lookup(&items), |_| None), [1, 2].map(id).to_vec());
        let worn = first.map(|item| WornItem {
            item,
            ..Default::default()
        });
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &HashSet::new(),
            info: lookup(&items),
        };
        let change = switch(&board, &second, &first).expect("switch");
        assert_eq!(change.wear, second.to_vec());
        assert_eq!(change.remove, [1, 2].map(id).to_vec(), "the ears of no head stay");
    }
}
