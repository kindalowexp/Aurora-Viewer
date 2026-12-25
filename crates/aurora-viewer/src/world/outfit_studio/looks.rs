//! The saved looks as the Studio's Looks tab manages them: what each one
//! holds, read once per inventory generation, whether all of it is worn,
//! which of its pieces its card shows when it has no picture of its own,
//! the look a name already belongs to, the name of a copy, whether moving
//! a look to the Trash takes anything but links with it, and a look edited
//! without wearing it: what it holds once a piece is added or taken out.
//! The changes themselves are the viewer's own outfit actions
//! (`appearance::Action::SaveStaged`, `Action::Category`), the ones the
//! Appearance window sends.

use super::board::Place;
use super::inventory::{item_info, original, outfit_contents};
use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, MAX_NAME_CHARS, clip_name};
use crate::world::appearance;
use crate::world::inventory::{Inventory, actions};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const AT_LINK: i32 = 24;
const AT_LINK_FOLDER: i32 = 25;
const FT_TRASH: i32 = 14;

/// The wearable originals of the saved looks (`inventory::outfit_contents`),
/// read once per inventory generation and only for the looks asked for:
/// the cards in sight, never every look's links every frame.
#[derive(Default)]
pub struct Contents {
    generation: Option<u64>,
    looks: HashMap<Uuid, Vec<Uuid>>,
}

impl Contents {
    pub fn of(&mut self, inv: &Inventory, folder: Uuid) -> &[Uuid] {
        if self.generation != Some(inv.generation) {
            self.generation = Some(inv.generation);
            self.looks.clear();
        }
        self.looks.entry(folder).or_insert_with(|| outfit_contents(inv, folder))
    }
}

/// Every wearable of a look is worn now; an empty look never is.
pub fn all_worn(contents: &[Uuid], worn: &HashSet<Uuid>) -> bool {
    !contents.is_empty() && contents.iter().all(|id| worn.contains(id))
}

/// The most pieces a look's card shows when the look has no picture of its
/// own: a 2×2 mosaic.
pub const MOSAIC: usize = 4;

/// The pieces a look without a picture of its own shows on its card: those
/// with a picture first, the ones that say most of the look before the
/// others (`rank`, see `mosaic_rank`), each rank in the look's order, then
/// pieces without a picture to fill the mosaic. None when no piece has a
/// picture: the card then shows the look's placeholder, not four of its
/// pieces' placeholders.
pub fn mosaic(contents: &[Uuid], mut pictured: impl FnMut(Uuid) -> bool, mut rank: impl FnMut(Uuid) -> u8) -> Vec<Uuid> {
    let (mut with, mut without): (Vec<Uuid>, Vec<Uuid>) = contents.iter().copied().partition(|id| pictured(*id));
    if with.is_empty() {
        return Vec::new();
    }
    // both sorts keep the look's order within a rank
    with.sort_by_cached_key(|id| rank(*id));
    if with.len() < MOSAIC {
        without.sort_by_cached_key(|id| rank(*id));
    }
    with.into_iter().chain(without).take(MOSAIC).collect()
}

/// How much a piece on `place` says of a look, lowest first: a dress or a
/// top, then hair, bottom and shoes, then jewellery and accessories, the
/// body, and last what hardly shows on the avatar (alphas, HUDs) or has no
/// place.
pub fn mosaic_rank(place: Option<Place>) -> u8 {
    match place {
        Some(Place::Dress | Place::Top) => 0,
        Some(Place::Hair | Place::Bottom | Place::Shoes) => 1,
        Some(Place::Jewelry | Place::Accessories | Place::Underwear | Place::Stockings) => 2,
        Some(Place::Body) => 3,
        Some(Place::Alpha | Place::Hud) | None => 4,
    }
}

/// The look already named `name`, spaces around either name left out;
/// the case counts, as two folder names differing in case are two names.
pub fn named(looks: &[(Uuid, String)], name: &str) -> Option<Uuid> {
    let name = name.trim();
    looks.iter().find(|(_, n)| n.trim() == name).map(|(id, _)| *id)
}

/// The name of a copy of `name`: `suffixed` puts the words of the copy
/// around it, and `name` is shortened until the whole holds in the 63
/// characters an outfit's name may have (`appearance::staged_save`).
pub fn copy_name(name: &str, suffixed: impl Fn(&str) -> String) -> String {
    let name = clip_name(name.trim());
    let full = suffixed(&name);
    if full.chars().count() <= MAX_NAME_CHARS {
        return clip_name(&full);
    }
    let room = MAX_NAME_CHARS.saturating_sub(suffixed("").chars().count());
    let short: String = name.chars().take(room).collect();
    clip_name(&suffixed(short.trim_end()))
}

/// A look's wearables in the order a copy saves them: clothing in the
/// layer order its links keep (`appearance::layer_rank`), so that the copy
/// numbers its layers the same way (`staged_save` numbers them in the order
/// it is given); everything else first, in the folder's order.
pub fn layered_contents(inv: &Inventory, folder: Uuid) -> Vec<Uuid> {
    let links = appearance::folder_links(inv, folder);
    let mut items = outfit_contents(inv, folder);
    items.sort_by_cached_key(|id| match inv.items.get(id).filter(|it| it.asset_type == AT_CLOTHING) {
        None => (0, String::new()),
        Some(it) => links
            .iter()
            .find(|l| !l.folder && l.target == *id)
            .map_or((u32::MAX, String::new()), |l| appearance::layer_rank(l, it.flags & 0xff)),
    });
    items
}

/// The look holds links only, its subfolders included: moved to the Trash,
/// it takes no item with it. An outfit saved by a viewer holds links, but a
/// user may have put items of their own in one; a folder not read yet is
/// not known to hold links only.
pub fn only_links(inv: &Inventory, folder: Uuid) -> bool {
    let mut todo = vec![folder];
    let mut seen = HashSet::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        if !appearance::loaded(inv, id) {
            return false;
        }
        let Some(f) = inv.folders.get(&id) else {
            return false;
        };
        if f.items
            .iter()
            .filter_map(|item| inv.items.get(item))
            .any(|it| !matches!(it.asset_type, AT_LINK | AT_LINK_FOLDER))
        {
            return false;
        }
        todo.extend(f.children.iter().copied());
    }
    true
}

/// A look whose links are all written back when they are replaced
/// (`appearance::staged_save` with `over`, which links wearables only):
/// a piece added or taken out then loses nothing else of it. A folder link,
/// or a link to something that is not worn (a gesture, a notecard), would
/// go with the rewrite, so such a look is edited in the inventory instead.
/// A broken link goes, as every outfit rewrite drops it, and an item kept
/// in the folder itself stays: the rewrite replaces links only.
pub fn rewritable(inv: &Inventory, folder: Uuid) -> bool {
    let Some(f) = inv.folders.get(&folder) else {
        return false;
    };
    f.items
        .iter()
        .filter_map(|id| inv.items.get(id))
        .filter(|it| it.parent == folder)
        .all(|it| match it.asset_type {
            AT_LINK_FOLDER => false,
            AT_LINK => inv
                .items
                .get(&it.asset_id)
                .is_none_or(|target| matches!(target.asset_type, AT_CLOTHING | AT_OBJECT | AT_BODYPART)),
            _ => true,
        })
}

/// The look holds `piece`: a link to it, or the item itself kept inside
/// its folder. Read without listing the look's contents, for a menu that
/// asks it of every look.
pub fn holds(inv: &Inventory, folder: Uuid, piece: Uuid) -> bool {
    inv.folders.get(&folder).is_some_and(|f| {
        f.items
            .iter()
            .filter_map(|id| inv.items.get(id))
            .filter(|it| it.parent == folder)
            .any(|it| it.id == piece || (it.asset_type == AT_LINK && it.asset_id == piece))
    })
}

/// The look holds `piece` as an item of its own, inside its folder, rather
/// than as a link: no rewrite of its links takes it out.
pub fn kept_inside(inv: &Inventory, folder: Uuid, piece: Uuid) -> bool {
    inv.items.get(&piece).is_some_and(|it| it.parent == folder)
}

/// The pieces a rewrite of the look's links starts from: its wearables in
/// the order a copy saves them (`layered_contents`, so that its clothing
/// keeps its layers), less the items kept inside its folder, which stay
/// where they are.
pub fn linked_contents(inv: &Inventory, folder: Uuid) -> Vec<Uuid> {
    let mut items = layered_contents(inv, folder);
    items.retain(|id| !kept_inside(inv, folder, *id));
    items
}

/// The wearable type of a body part (shape, skin, hair, eyes); none for
/// anything else.
pub fn body_part(inv: &Inventory, id: Uuid) -> Option<u8> {
    inv.items
        .get(&id)
        .filter(|it| it.asset_type == AT_BODYPART)
        .map(|it| (it.flags & 0xff) as u8)
}

/// What a drop or a menu offers a look.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Offered {
    /// The pieces a look can link, each once, in the order offered.
    pub pieces: Vec<Uuid>,
    /// Wearables of the Library or the Trash: a look links only the user's
    /// own items, as `actions::paste` refuses to link those.
    pub elsewhere: usize,
}

/// The pieces `ids` offer a look: an item stands for itself, a link for
/// its original, a folder for the wearables it holds (`outfit_contents`,
/// as wearing it reads them); the viewer's bridge and coalesced objects,
/// which are never worn, left out.
pub fn offered(inv: &Inventory, ids: &[Uuid]) -> Offered {
    let trash = appearance::system_folder(inv, FT_TRASH);
    let mut out = Offered::default();
    for id in ids {
        let found: Vec<Uuid> = if inv.folders.contains_key(id) {
            outfit_contents(inv, *id)
        } else {
            original(inv, *id).into_iter().collect()
        };
        for piece in found {
            let Some(it) = inv.items.get(&piece) else {
                continue;
            };
            if item_info(inv, piece).is_none() || appearance::is_bridge(inv, piece) || appearance::coalesced(it) {
                continue;
            }
            if actions::library(inv, piece) || trash.is_some_and(|folder| actions::under(inv, piece, folder)) {
                out.elsewhere += 1;
                continue;
            }
            if !out.pieces.contains(&piece) {
                out.pieces.push(piece);
            }
        }
    }
    out
}

/// What adding pieces to a look gives (`with_pieces`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Added {
    /// The look's new links, in the order it saves them.
    pub items: Vec<Uuid>,
    /// The pieces that go in.
    pub added: Vec<Uuid>,
    /// The body parts they take the place of.
    pub replaced: Vec<Uuid>,
    /// The pieces the look holds already, left as they are.
    pub already: Vec<Uuid>,
}

/// `pieces` added to a look whose links are `contents` (in the order it
/// saves them, `linked_contents`) and which holds `held` in all (its items
/// kept inside its folder too). A piece it holds already is left out. A
/// body part takes the place of the one of its kind (`body_part`): a look
/// holds one shape, one skin, one hair base and one eyes, as the avatar
/// wears them. Any other piece goes last, so new clothing lies over the
/// layers of its kind, as wearing it with Add puts it.
pub fn with_pieces(contents: &[Uuid], held: &[Uuid], pieces: &[Uuid], body_part: impl Fn(Uuid) -> Option<u8>) -> Added {
    let mut out = Added {
        items: contents.to_vec(),
        ..Default::default()
    };
    for &piece in pieces {
        if out.added.contains(&piece) || out.already.contains(&piece) {
            continue;
        }
        if out.items.contains(&piece) || held.contains(&piece) {
            out.already.push(piece);
            continue;
        }
        let same = body_part(piece).and_then(|kind| out.items.iter().position(|id| body_part(*id) == Some(kind)));
        match same {
            Some(at) => {
                let old = std::mem::replace(&mut out.items[at], piece);
                // two of a kind offered together: the last one stays
                if out.added.contains(&old) {
                    out.added.retain(|id| *id != old);
                } else {
                    out.replaced.push(old);
                }
            }
            None => out.items.push(piece),
        }
        out.added.push(piece);
    }
    out
}

/// The look's links without `piece`, in their order; none when its links
/// do not hold it.
pub fn without_piece(contents: &[Uuid], piece: Uuid) -> Option<Vec<Uuid>> {
    contents
        .contains(&piece)
        .then(|| contents.iter().copied().filter(|id| *id != piece).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: format!("folder {n}"),
                    type_default: kind,
                    ..Default::default()
                },
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
        if let Some(p) = inv.folders.get_mut(&id(parent)) {
            p.children.push(id(n));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, asset: u128, flags: u32, desc: &str) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                desc: desc.into(),
                asset_type,
                asset_id: id(asset),
                flags,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    /// My Outfits (1) with a look (2) linking a shirt, an overshirt, boots
    /// and a shape kept in a folder of the user's (3).
    fn wardrobe() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, appearance::FT_MY_OUTFITS);
        folder(&mut inv, 2, 1, appearance::FT_OUTFIT);
        folder(&mut inv, 3, 0, -1);
        item(&mut inv, 10, 3, "Shirt", AT_CLOTHING, 100, 4, "");
        item(&mut inv, 11, 3, "Overshirt", AT_CLOTHING, 101, 4, "");
        item(&mut inv, 12, 3, "Boots", super::super::AT_OBJECT, 102, 0, "");
        item(&mut inv, 13, 3, "Shape", super::super::AT_BODYPART, 103, 0, "");
        // the overshirt over the shirt: layer 1 is linked before layer 0
        item(&mut inv, 20, 2, "Overshirt", AT_LINK, 11, 0, "@401");
        item(&mut inv, 21, 2, "Boots", AT_LINK, 12, 0, "");
        item(&mut inv, 22, 2, "Shirt", AT_LINK, 10, 0, "@400");
        item(&mut inv, 23, 2, "Shape", AT_LINK, 13, 0, "");
        inv
    }

    #[test]
    fn a_looks_contents_are_read_once_per_inventory_generation() {
        let mut inv = wardrobe();
        let mut contents = Contents::default();
        assert_eq!(contents.of(&inv, id(2)), &[id(11), id(12), id(10), id(13)][..]);
        // a link taken out without a new generation: the cache still answers
        inv.items.remove(&id(21));
        assert_eq!(contents.of(&inv, id(2)).len(), 4, "read from the cache");
        inv.generation += 1;
        assert_eq!(contents.of(&inv, id(2)), &[id(11), id(10), id(13)][..], "read again");
        assert!(contents.of(&inv, id(99)).is_empty(), "an unknown folder holds nothing");
    }

    #[test]
    fn a_look_is_worn_when_every_wearable_of_it_is() {
        let worn: HashSet<Uuid> = [id(10), id(11), id(12)].into_iter().collect();
        assert!(all_worn(&[id(10), id(11)], &worn));
        assert!(!all_worn(&[id(10), id(13)], &worn), "the shape is not worn");
        assert!(!all_worn(&[], &worn), "an empty look is never worn");
    }

    #[test]
    fn a_looks_mosaic_shows_its_pictured_clothes_first() {
        // a HUD, a shape, a dress, shoes, hair and a top; the shape and the
        // hair have no picture
        let place = |x: Uuid| match x.as_u128() {
            1 => Some(Place::Hud),
            2 => Some(Place::Body),
            3 => Some(Place::Dress),
            4 => Some(Place::Shoes),
            5 => Some(Place::Hair),
            6 => Some(Place::Top),
            _ => None,
        };
        let contents: Vec<Uuid> = (1..=6).map(id).collect();
        assert_eq!(
            mosaic(&contents, |x| [id(1), id(3), id(4), id(6)].contains(&x), |x| mosaic_rank(place(x))),
            vec![id(3), id(6), id(4), id(1)],
            "the dress and the top in the look's order, then the shoes; the HUD's picture last"
        );
    }

    #[test]
    fn a_mosaic_fills_up_with_pieces_without_a_picture() {
        let contents = vec![id(1), id(2), id(3)];
        assert_eq!(
            mosaic(&contents, |x| x == id(2), |_| 0),
            vec![id(2), id(1), id(3)],
            "the pictured piece first, then the others in the look's order"
        );
        let ranked = mosaic(&contents, |x| x == id(3), |x| if x == id(1) { 4 } else { 0 });
        assert_eq!(ranked, vec![id(3), id(2), id(1)], "the pieces without a picture by rank too");
        let many: Vec<Uuid> = (1..=9).map(id).collect();
        let shown = mosaic(&many, |x| x == id(9), |_| 0);
        assert_eq!(shown.len(), MOSAIC, "a 2×2 mosaic at most");
        assert_eq!(shown[0], id(9));
    }

    #[test]
    fn a_look_without_any_picture_has_no_mosaic() {
        assert!(mosaic(&[id(1), id(2)], |_| false, |_| 0).is_empty(), "its placeholder instead");
        assert!(mosaic(&[], |_| true, |_| 0).is_empty(), "an empty look");
    }

    #[test]
    fn the_clothes_rank_before_the_body_and_the_huds() {
        assert!(mosaic_rank(Some(Place::Dress)) < mosaic_rank(Some(Place::Shoes)));
        assert!(mosaic_rank(Some(Place::Shoes)) < mosaic_rank(Some(Place::Jewelry)));
        assert!(mosaic_rank(Some(Place::Jewelry)) < mosaic_rank(Some(Place::Body)));
        assert!(mosaic_rank(Some(Place::Body)) < mosaic_rank(Some(Place::Hud)));
        assert_eq!(mosaic_rank(Some(Place::Alpha)), mosaic_rank(None));
    }

    #[test]
    fn the_look_a_name_belongs_to_is_found_by_its_exact_name() {
        let looks = vec![(id(2), "Party".to_string()), (id(4), "Office ".to_string())];
        assert_eq!(named(&looks, "Party"), Some(id(2)));
        assert_eq!(named(&looks, " Office"), Some(id(4)), "spaces around the names do not count");
        assert_eq!(named(&looks, "party"), None, "the case counts");
        assert_eq!(named(&looks, "Part"), None);
    }

    #[test]
    fn a_copys_name_holds_in_an_outfits_63_characters() {
        let copy = |name: &str| format!("{name} copy");
        assert_eq!(copy_name("Party", copy), "Party copy");
        assert_eq!(copy_name("  Party  ", copy), "Party copy");
        let long = "x".repeat(70);
        let named = copy_name(&long, copy);
        assert_eq!(named.chars().count(), MAX_NAME_CHARS);
        assert!(named.ends_with(" copy"), "the words of the copy stay: {named}");
        let spaced = format!("{} yyyyyyyy", "a".repeat(57));
        assert_eq!(
            copy_name(&spaced, copy),
            format!("{} copy", "a".repeat(57)),
            "cut on a space: no space left before the words"
        );
    }

    #[test]
    fn a_copy_keeps_the_layer_order_of_the_looks_clothing() {
        let inv = wardrobe();
        assert_eq!(
            layered_contents(&inv, id(2)),
            vec![id(12), id(13), id(10), id(11)],
            "the boots and the shape first, then the shirt under the overshirt"
        );
    }

    #[test]
    fn a_look_of_links_takes_no_item_to_the_trash() {
        let mut inv = wardrobe();
        assert!(only_links(&inv, id(2)));
        folder(&mut inv, 5, 2, -1);
        item(&mut inv, 30, 5, "Folder link", AT_LINK_FOLDER, 3, 0, "");
        assert!(only_links(&inv, id(2)), "a folder link is a link too");
        item(&mut inv, 31, 5, "Earrings", super::super::AT_OBJECT, 104, 0, "");
        assert!(!only_links(&inv, id(2)), "an item of its own in a subfolder");
        let mut inv = wardrobe();
        inv.folders.get_mut(&id(2)).expect("look").state = FetchState::Unknown;
        assert!(!only_links(&inv, id(2)), "not read yet: not known");
    }

    /// The look of `wardrobe` as a rewrite saves it: the boots and the
    /// shape, then the shirt under the overshirt.
    fn saved() -> Vec<Uuid> {
        vec![id(12), id(13), id(10), id(11)]
    }

    /// The shape (13) and a second shape (15) are shapes, 16 is eyes.
    fn body(x: Uuid) -> Option<u8> {
        match x.as_u128() {
            13 | 15 | 17 => Some(super::super::wt::SHAPE),
            16 => Some(super::super::wt::EYES),
            _ => None,
        }
    }

    #[test]
    fn a_piece_added_to_a_look_goes_last() {
        let added = with_pieces(&saved(), &saved(), &[id(14)], body);
        assert_eq!(added.items, vec![id(12), id(13), id(10), id(11), id(14)], "over the look's layers");
        assert_eq!(added.added, vec![id(14)]);
        assert!(added.replaced.is_empty() && added.already.is_empty());
    }

    #[test]
    fn a_piece_the_look_holds_already_is_left_as_it_is() {
        let added = with_pieces(&saved(), &saved(), &[id(10)], body);
        assert_eq!(added.items, saved(), "nothing changes");
        assert!(added.added.is_empty());
        assert_eq!(added.already, vec![id(10)]);
        // an item kept inside the look's folder is in it too
        let held = [saved(), vec![id(30)]].concat();
        let kept = with_pieces(&saved(), &held, &[id(30), id(14), id(14)], body);
        assert_eq!(kept.already, vec![id(30)]);
        assert_eq!(kept.added, vec![id(14)], "offered twice, added once");
        assert_eq!(kept.items.len(), 5);
    }

    #[test]
    fn a_body_part_takes_the_place_of_the_one_of_its_kind() {
        let added = with_pieces(&saved(), &saved(), &[id(15), id(16)], body);
        assert_eq!(
            added.items,
            vec![id(12), id(15), id(10), id(11), id(16)],
            "the new shape where the old one was; the eyes, the look had none, last"
        );
        assert_eq!(added.added, vec![id(15), id(16)]);
        assert_eq!(added.replaced, vec![id(13)]);
        // two shapes offered together: the last one stays
        let two = with_pieces(&saved(), &saved(), &[id(15), id(17)], body);
        assert_eq!(two.items, vec![id(12), id(17), id(10), id(11)]);
        assert_eq!(two.added, vec![id(17)]);
        assert_eq!(two.replaced, vec![id(13)], "the look's own shape, not the one offered first");
    }

    #[test]
    fn a_piece_taken_out_leaves_the_others_in_their_order() {
        assert_eq!(without_piece(&saved(), id(10)), Some(vec![id(12), id(13), id(11)]));
        assert_eq!(without_piece(&saved(), id(99)), None, "not in the look");
        assert_eq!(without_piece(&[id(12)], id(12)), Some(Vec::new()), "the last piece leaves nothing");
    }

    #[test]
    fn a_rewrite_starts_from_the_looks_links_in_their_layers() {
        let mut inv = wardrobe();
        assert_eq!(linked_contents(&inv, id(2)), saved());
        // an item kept inside the look itself: in it, but no link to rewrite
        item(&mut inv, 30, 2, "Earrings", super::super::AT_OBJECT, 104, 0, "");
        assert!(outfit_contents(&inv, id(2)).contains(&id(30)));
        assert!(kept_inside(&inv, id(2), id(30)));
        assert!(!kept_inside(&inv, id(2), id(10)), "the shirt is linked");
        assert_eq!(linked_contents(&inv, id(2)), saved());
        assert_eq!(body_part(&inv, id(13)), Some(super::super::wt::SHAPE));
        assert_eq!(body_part(&inv, id(10)), None, "clothing is no body part");
        assert!(holds(&inv, id(2), id(10)), "through its link");
        assert!(holds(&inv, id(2), id(30)), "kept inside");
        assert!(!holds(&inv, id(2), id(14)));
        assert!(!holds(&inv, id(99), id(10)), "an unknown folder holds nothing");
    }

    #[test]
    fn a_look_of_wearable_links_is_rewritten_without_loss() {
        let mut inv = wardrobe();
        assert!(rewritable(&inv, id(2)));
        item(&mut inv, 30, 2, "Earrings", super::super::AT_OBJECT, 104, 0, "");
        assert!(rewritable(&inv, id(2)), "an item of its own stays where it is");
        item(&mut inv, 31, 2, "Gone", AT_LINK, 999, 0, "");
        assert!(rewritable(&inv, id(2)), "a broken link goes, as with every rewrite");
        item(&mut inv, 32, 3, "Wave", 21, 105, 0, "");
        item(&mut inv, 33, 2, "Wave", AT_LINK, 32, 0, "");
        assert!(!rewritable(&inv, id(2)), "a gesture's link would be lost");
        let mut inv = wardrobe();
        item(&mut inv, 34, 2, "Accessories", AT_LINK_FOLDER, 3, 0, "");
        assert!(!rewritable(&inv, id(2)), "a folder link would be lost");
        assert!(!rewritable(&inv, id(99)), "an unknown folder");
    }

    #[test]
    fn a_look_is_offered_the_users_own_wearables_each_once() {
        let mut inv = wardrobe();
        // the overshirt through its link, the boots, then the folder of
        // all four: each once
        let offer = offered(&inv, &[id(20), id(12), id(3), id(12)]);
        assert_eq!(offer.pieces, vec![id(11), id(12), id(10), id(13)]);
        assert_eq!(offer.elsewhere, 0);
        // a coalesced object is never worn; a texture is no piece
        item(
            &mut inv,
            40,
            3,
            "Two chairs",
            super::super::AT_OBJECT,
            106,
            crate::ui::inventory::OBJECT_HAS_MULTIPLE_ITEMS,
            "",
        );
        item(&mut inv, 41, 3, "Photo", 0, 107, 0, "");
        assert!(offered(&inv, &[id(40), id(41)]).pieces.is_empty());
        // the Library's and the Trash's wearables are counted apart
        folder(&mut inv, 50, 0, 8);
        inv.root = id(50);
        folder(&mut inv, 51, 50, FT_TRASH);
        folder(&mut inv, 52, 0, -1);
        inv.folders.get_mut(&id(52)).expect("library folder").library = true;
        item(&mut inv, 42, 51, "Old shoes", super::super::AT_OBJECT, 108, 0, "");
        item(&mut inv, 43, 52, "Library hair", super::super::AT_BODYPART, 109, 2, "");
        let offer = offered(&inv, &[id(42), id(43), id(10)]);
        assert_eq!(offer.pieces, vec![id(10)]);
        assert_eq!(offer.elsewhere, 2);
    }
}
