//! Matching pieces, the Studio's "Goes with it": the other wearable items
//! of the product an item came in. Second Life clothing is sold as a
//! folder: a top with its skirt, jewellery, alpha and HUD, often with one
//! subfolder per body it fits ("Maitreya", "Legacy"…). The pieces are read
//! from the folders alone: the item's own folder, and, when that folder is
//! one of a few subfolders of a parent that reads as one product, the
//! parent's own items and those subfolders too, each folder a group under
//! its name. Aurora's own: none of the reference viewers has it.
//!
//! Nothing is guessed from the names: a folder the user sorted many
//! products into (more subfolders or more wearables than one product
//! holds), a system folder, a saved look, the Trash and the Library give
//! no pieces.
//!
//! "Wear the whole set" wears one version of each product card the pieces
//! are on (`whole`, `wearing`), never every version of the folder: the
//! version a card starts on (`variants::start`), the ones that ask (a size
//! to pick) left to the card's pick panel.

use super::unpack::Index;
use super::variants;
use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, ItemInfo, inventory as studio_inv, is_hud_point};
use crate::natural_order;
use crate::world::appearance::{self, FT_MY_OUTFITS};
use crate::world::inventory::{Inventory, actions};
use std::collections::HashSet;
use std::sync::Arc;
use uuid::Uuid;

const FT_TRASH: i32 = 14;
/// A product's parent holds a few subfolders, one per body or part; a
/// folder with more is the user's own sorting of several products.
const MAX_SUBFOLDERS: usize = 12;
/// The wearable items of one product, every body included; more is a
/// collection.
const MAX_WEARABLES: usize = 60;
/// The most wearables of a folder whose items all say its name (`roomy`).
const MAX_ROOMY: usize = 400;
/// The pieces read at most, the item's own folder first: those of the
/// largest folder that is one product. The section shows one picture a
/// product card, so that many colours of one piece leave the others their
/// room.
const MAX_PIECES: usize = MAX_ROOMY;
/// How deep a product's subfolders are read ("Maitreya/Alpha").
const DEPTH: usize = 3;

/// One folder's pieces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The folder's name.
    pub name: String,
    /// The pieces in name order, never the item itself.
    pub items: Vec<Uuid>,
    /// The folder of the item itself: the pieces "Wear the whole set" puts on.
    pub own: bool,
}

/// A piece offered beside an item: not a body part (wearing one replaces
/// the avatar's own) and not a HUD (the side panel has HUDs of their own).
pub fn is_piece(it: &ItemInfo) -> bool {
    !it.is_bodypart() && !it.saved_point().is_some_and(is_hud_point)
}

/// The pieces that go with `item` (an original, or a link to one), its own
/// folder's group first, then the product folder's own items, then the
/// other subfolders by name; empty when its folder is no product. `boxes`:
/// what the inventory says of the boxes, which are no pieces.
pub fn goes_with(inv: &Inventory, boxes: &Index, item: Uuid) -> Vec<Group> {
    let Some(item) = studio_inv::original(inv, item) else {
        return Vec::new();
    };
    let Some(folder) = inv.items.get(&item).map(|it| it.parent) else {
        return Vec::new();
    };
    if actions::library(inv, item) || actions::in_type(inv, item, FT_TRASH) {
        return Vec::new();
    }
    let my_outfits = appearance::system_folder(inv, FT_MY_OUTFITS);
    if !normal(inv, folder, my_outfits) {
        return Vec::new();
    }
    // the product: the parent when the item's folder is one of its body
    // folders, else the item's own folder
    let parent = inv.folders.get(&folder).map(|f| f.info.parent);
    let (root, deep) = match parent.filter(|p| subfolders(inv, *p).len() >= 2 && product(inv, *p, my_outfits)) {
        Some(parent) => (parent, true),
        None if product(inv, folder, my_outfits) => (folder, true),
        None if wearables(inv, folder, 0, MAX_WEARABLES) <= MAX_WEARABLES => (folder, false),
        None => return Vec::new(),
    };
    let name = |id: Uuid| inv.folders.get(&id).map(|f| f.info.name.clone()).unwrap_or_default();
    let mut groups = vec![Group {
        name: name(root),
        items: pieces(inv, boxes, root, 0, item),
        own: root == folder,
    }];
    if deep {
        let mut others: Vec<Group> = subfolders(inv, root)
            .into_iter()
            .map(|sub| Group {
                name: name(sub),
                items: pieces(inv, boxes, sub, DEPTH - 1, item),
                own: sub == folder,
            })
            .collect();
        others.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| natural_order::cmp(&a.name, &b.name)));
        // the item's own folder before the product's loose items
        if others.first().is_some_and(|g| g.own) {
            groups.insert(0, others.remove(0));
        }
        groups.extend(others);
    }
    let mut room = MAX_PIECES;
    for group in &mut groups {
        group.items.truncate(room);
        room -= group.items.len();
    }
    groups.retain(|g| !g.items.is_empty());
    groups
}

/// A folder of the user's own that may hold a product: not a system
/// folder nor a saved look (their `type_default` is set), not the root,
/// not in the Library nor under My Outfits.
pub(super) fn normal(inv: &Inventory, folder: Uuid, my_outfits: Option<Uuid>) -> bool {
    inv.folders
        .get(&folder)
        .is_some_and(|f| f.info.type_default == -1 && !f.library && folder != inv.root && folder != inv.lib_root)
        && my_outfits.is_none_or(|m| !actions::under(inv, folder, m))
}

/// A normal folder small enough to be one product, its subfolders included.
pub(super) fn product(inv: &Inventory, folder: Uuid, my_outfits: Option<Uuid>) -> bool {
    normal(inv, folder, my_outfits)
        && subfolders(inv, folder).len() <= MAX_SUBFOLDERS
        && wearables(inv, folder, DEPTH, MAX_WEARABLES) <= MAX_WEARABLES
}

/// A normal folder with room for one big product (a makeup in every colour):
/// few subfolders, but more wearables than `product` allows. The caller asks
/// for more before it takes the folder for a product.
pub(super) fn roomy(inv: &Inventory, folder: Uuid, my_outfits: Option<Uuid>) -> bool {
    normal(inv, folder, my_outfits)
        && subfolders(inv, folder).len() <= MAX_SUBFOLDERS
        && wearables(inv, folder, DEPTH, MAX_ROOMY) <= MAX_ROOMY
}

pub(super) fn subfolders(inv: &Inventory, folder: Uuid) -> Vec<Uuid> {
    inv.folders
        .get(&folder)
        .into_iter()
        .flat_map(|f| f.children.iter().copied())
        .filter(|c| inv.folders.get(c).is_some_and(|f| f.info.parent == folder))
        .collect()
}

fn is_wearable(asset_type: i32) -> bool {
    matches!(asset_type, AT_CLOTHING | AT_OBJECT | AT_BODYPART)
}

/// The wearable originals of `folder` and of its subfolders `depth` levels
/// down; stops counting past `limit`.
fn wearables(inv: &Inventory, folder: Uuid, depth: usize, limit: usize) -> usize {
    let mut count = 0;
    let mut stack = vec![(folder, depth)];
    while let Some((at, depth)) = stack.pop() {
        let Some(f) = inv.folders.get(&at) else {
            continue;
        };
        count += f
            .items
            .iter()
            .filter_map(|id| inv.items.get(id))
            .filter(|it| it.parent == at && is_wearable(it.asset_type))
            .count();
        if count > limit {
            break;
        }
        if depth > 0 {
            stack.extend(subfolders(inv, at).into_iter().map(|sub| (sub, depth - 1)));
        }
    }
    count
}

/// The pieces of `folder` and of its subfolders `depth` levels down, by
/// name: wearable originals (links lead to them), `subject`, the viewer's
/// bridge and the unpack boxes left out.
fn pieces(inv: &Inventory, boxes: &Index, folder: Uuid, depth: usize, subject: Uuid) -> Vec<Uuid> {
    let mut found: Vec<(Uuid, &str)> = Vec::new();
    let mut stack = vec![(folder, depth)];
    while let Some((at, depth)) = stack.pop() {
        let Some(f) = inv.folders.get(&at) else {
            continue;
        };
        for id in &f.items {
            let Some(it) = inv.items.get(id).filter(|it| it.parent == at && *id != subject) else {
                continue;
            };
            if appearance::is_bridge(inv, *id) || found.iter().any(|(seen, _)| seen == id) {
                continue;
            }
            // a box, unpacked or not, is no piece of the product (`unpack`)
            if boxes.looks_like_box(it) {
                continue;
            }
            if studio_inv::item_info(inv, *id).is_some_and(|info| is_piece(&info)) {
                found.push((*id, it.name.as_str()));
            }
        }
        if depth > 0 {
            stack.extend(subfolders(inv, at).into_iter().map(|sub| (sub, depth - 1)));
        }
    }
    found.sort_by_cached_key(|(_, name)| natural_order::key(name));
    found.into_iter().map(|(id, _)| id).collect()
}

/// The pieces of a set as "Wear the whole set" wears them: by the product
/// cards they are on, each card once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Whole {
    /// The cards the pieces are on, as `variants::Groups::all` lists them,
    /// in the order of the pieces.
    pub cards: Vec<usize>,
    /// The pieces on no card, each worn as it is.
    pub loose: Vec<Uuid>,
}

impl Whole {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.loose.is_empty()
    }
}

/// The pieces of `set` (unpack boxes left out by the caller) by the card
/// each is on (`card`: its place in `variants::Groups::all`, for a version,
/// an extra, an alpha or a HUD of it alike), each card once; the pieces on
/// none stay loose.
pub fn whole(set: &[Uuid], card: impl Fn(Uuid) -> Option<usize>) -> Whole {
    let mut out = Whole::default();
    for id in set {
        match card(*id) {
            Some(at) if !out.cards.contains(&at) => out.cards.push(at),
            Some(_) => {}
            None if !out.loose.contains(id) => out.loose.push(*id),
            None => {}
        }
    }
    out
}

/// Whether a card has a version on: one of its versions, a copy of one, or
/// one of the user's own variations.
pub fn card_on(group: &variants::Group, worn: &HashSet<Uuid>) -> bool {
    group.members.iter().any(|id| worn.contains(id))
        || super::copies::of_main(group).any(|id| worn.contains(id))
        || group.variations.iter().any(|v| v.items.iter().any(|id| worn.contains(id)))
}

/// Whether the whole set is on: a version of each of its cards and each
/// loose piece. "Wear the whole set" has nothing left to put on then.
pub fn complete(whole: &Whole, all: &[variants::Group], worn: &HashSet<Uuid>) -> bool {
    whole.cards.iter().all(|at| all.get(*at).is_none_or(|g| card_on(g, worn))) && whole.loose.iter().all(|id| worn.contains(id))
}

/// What one press of "Wear the whole set" puts on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wearing {
    /// Every piece to wear in one change: the version each card that does
    /// not ask starts on, with what goes on with it, then the loose pieces.
    pub items: Vec<Uuid>,
    /// The first card that asks (a size to pick, a body the worn one does
    /// not settle), as `variants::Groups::all` lists it: its pick panel
    /// opens once the rest is on.
    pub asks: Option<usize>,
}

/// One version per card of `whole` that has none on: what each card starts
/// on (`start`, `variants::start`) and puts on (`items`,
/// `variants::wear_items`); a card that asks, or whose start puts nothing
/// on, waits for its pick panel. The loose pieces not worn go on as they
/// are.
pub fn wearing(
    whole: &Whole,
    all: &[variants::Group],
    worn: &HashSet<Uuid>,
    start: impl Fn(&variants::Group) -> variants::Start,
    items: impl Fn(&variants::Group, &variants::Choice) -> Vec<Uuid>,
) -> Wearing {
    let mut out = Wearing::default();
    for at in &whole.cards {
        let Some(group) = all.get(*at) else {
            continue;
        };
        if card_on(group, worn) {
            continue;
        }
        let begin = start(group);
        let picked = if begin.asks { Vec::new() } else { items(group, &begin.choice) };
        if picked.is_empty() {
            out.asks = out.asks.or(Some(*at));
            continue;
        }
        for id in picked {
            if !out.items.contains(&id) {
                out.items.push(id);
            }
        }
    }
    for id in &whole.loose {
        if !worn.contains(id) && !out.items.contains(id) {
            out.items.push(*id);
        }
    }
    out
}

/// The pieces of one item, found again once the inventory or what is known
/// of its boxes changed or the item is another one, not every frame.
#[derive(Default)]
pub struct Cache {
    key: Option<(u64, Uuid)>,
    /// What was known of the boxes: read a moment after the inventory
    /// changed (`reading`), so it can be of an older one than the key says.
    boxes: Arc<Index>,
    groups: Arc<Vec<Group>>,
}

impl Cache {
    pub fn get(&mut self, inv: &Inventory, boxes: &Arc<Index>, item: Uuid) -> Arc<Vec<Group>> {
        let key = (inv.generation, item);
        if self.key != Some(key) || !Arc::ptr_eq(&self.boxes, boxes) {
            self.key = Some(key);
            self.boxes = Arc::clone(boxes);
            self.groups = Arc::new(goes_with(inv, boxes, item));
        }
        self.groups.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::{Place, Refusal, Worn};
    use super::super::unpack;
    use super::super::{Data, WornItem, wt};
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};
    use std::collections::HashSet;

    const AT_LINK: i32 = 24;
    const AT_TEXTURE: i32 = 0;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn goes_with(inv: &Inventory, item: Uuid) -> Vec<Group> {
        super::goes_with(inv, &unpack::index(inv), item)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32, name: &str) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: name.into(),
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

    /// `flags`: the wearable type of clothing, the saved point of an object.
    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, flags: u32) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                flags,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    /// The inventory's root (1), Clothing (2), Trash (3), My Outfits (4).
    fn inventory() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 5, "Clothing");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 4, 1, FT_MY_OUTFITS, "My Outfits");
        inv
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    #[test]
    fn the_pieces_of_its_own_folder_by_name_without_itself_huds_body_parts_or_links() {
        let mut inv = inventory();
        folder(&mut inv, 10, 2, -1, "Kira Outfit");
        item(&mut inv, 20, 10, "Kira Top", AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 21, 10, "Kira Skirt", AT_OBJECT, 1);
        item(&mut inv, 22, 10, "Kira Necklace", AT_OBJECT, 3);
        item(&mut inv, 23, 10, "Kira HUD", AT_OBJECT, 33);
        item(&mut inv, 24, 10, "Kira Shape", AT_BODYPART, u32::from(wt::SHAPE));
        item(&mut inv, 25, 10, "Kira Ad", AT_TEXTURE, 0);
        inv.items.insert(
            id(26),
            InvItem {
                id: id(26),
                parent: id(10),
                name: "Kira Skirt link".into(),
                asset_type: AT_LINK,
                asset_id: id(21),
                ..Default::default()
            },
        );
        inv.folders.get_mut(&id(10)).expect("folder").items.push(id(26));
        let groups = goes_with(&inv, id(20));
        assert_eq!(
            groups,
            vec![Group {
                name: "Kira Outfit".into(),
                items: ids(&[22, 21]),
                own: true,
            }]
        );
        let from_link = goes_with(&inv, id(26));
        assert_eq!(from_link.len(), 1);
        assert_eq!(from_link[0].items, ids(&[22, 20]), "a link stands for its original");
        assert!(
            goes_with(&inv, id(23)).iter().all(|g| !g.items.contains(&id(23))),
            "never the item itself"
        );
    }

    #[test]
    fn body_folders_of_one_product_are_grouped_by_their_names() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Kira Outfit");
        folder(&mut inv, 11, 10, -1, "Maitreya");
        folder(&mut inv, 12, 10, -1, "Legacy");
        folder(&mut inv, 13, 10, -1, "eBody");
        folder(&mut inv, 14, 10, -1, "HUD");
        folder(&mut inv, 15, 11, -1, "Alpha");
        item(&mut inv, 20, 10, "Kira Earrings", AT_OBJECT, 13);
        item(&mut inv, 30, 11, "Kira Top M", AT_OBJECT, 6);
        item(&mut inv, 31, 11, "Kira Skirt M", AT_OBJECT, 1);
        item(&mut inv, 32, 15, "Kira Alpha M", AT_CLOTHING, u32::from(wt::ALPHA));
        item(&mut inv, 40, 12, "Kira Top L", AT_OBJECT, 6);
        item(&mut inv, 41, 12, "Kira Skirt L", AT_OBJECT, 1);
        item(&mut inv, 50, 13, "Kira Top E", AT_OBJECT, 6);
        item(&mut inv, 60, 14, "Kira HUD", AT_OBJECT, 33);
        let groups = goes_with(&inv, id(30));
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            ["Maitreya", "Kira Outfit", "eBody", "Legacy"],
            "its own folder first, the product's loose pieces next, a folder of HUDs only left out"
        );
        assert_eq!(groups[0].items, ids(&[32, 31]), "its folder's own subfolders belong to it");
        assert!(groups[0].own);
        assert!(groups[1..].iter().all(|g| !g.own));
        assert_eq!(groups[3].items, ids(&[41, 40]));
        let from_top = goes_with(&inv, id(20));
        let names: Vec<&str> = from_top.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            ["eBody", "Legacy", "Maitreya"],
            "from the product's own folder, its body folders"
        );
        assert!(from_top.iter().all(|g| !g.own), "nothing else in its own folder");
        assert_eq!(from_top[2].items, ids(&[32, 31, 30]));
    }

    #[test]
    fn a_collection_sorted_by_the_user_is_no_product() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Tops");
        for n in 0..=MAX_SUBFOLDERS as u128 {
            folder(&mut inv, 100 + n, 10, -1, &format!("Top {n}"));
            item(&mut inv, 1000 + n, 100 + n, &format!("Shirt {n}"), AT_OBJECT, 6);
        }
        item(&mut inv, 2000, 100, "Shirt 0 bracelet", AT_OBJECT, 5);
        let groups = goes_with(&inv, id(1000));
        assert_eq!(groups.len(), 1, "too many subfolders: its own folder only");
        assert_eq!(groups[0].items, ids(&[2000]));
        // two subfolders, but more wearables than one product holds
        folder(&mut inv, 20, 1, -1, "Everything");
        folder(&mut inv, 21, 20, -1, "Dresses");
        folder(&mut inv, 22, 20, -1, "Shoes");
        item(&mut inv, 3000, 21, "Red Dress", AT_OBJECT, 1);
        item(&mut inv, 3001, 21, "Red Dress belt", AT_OBJECT, 1);
        for n in 0..=MAX_WEARABLES as u128 {
            item(&mut inv, 4000 + n, 22, &format!("Shoe {n}"), AT_OBJECT, 7);
        }
        let groups = goes_with(&inv, id(3000));
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].items, ids(&[3001]));
        assert!(goes_with(&inv, id(4000)).is_empty(), "a flat folder of many items gives nothing");
    }

    #[test]
    fn system_folders_saved_looks_the_trash_and_the_library_give_nothing() {
        let mut inv = inventory();
        item(&mut inv, 20, 2, "Loose Shirt", AT_OBJECT, 6);
        item(&mut inv, 21, 2, "Loose Pants", AT_OBJECT, 1);
        assert!(goes_with(&inv, id(20)).is_empty(), "a system folder is no product");
        folder(&mut inv, 10, 4, appearance::FT_OUTFIT, "Party");
        item(&mut inv, 30, 10, "Party Top", AT_OBJECT, 6);
        item(&mut inv, 31, 10, "Party Skirt", AT_OBJECT, 1);
        assert!(goes_with(&inv, id(30)).is_empty(), "a saved look");
        folder(&mut inv, 11, 4, -1, "Old looks");
        item(&mut inv, 32, 11, "Old Top", AT_OBJECT, 6);
        item(&mut inv, 33, 11, "Old Skirt", AT_OBJECT, 1);
        assert!(goes_with(&inv, id(32)).is_empty(), "anything under My Outfits");
        folder(&mut inv, 12, 3, -1, "Deleted Outfit");
        item(&mut inv, 40, 12, "Deleted Top", AT_OBJECT, 6);
        item(&mut inv, 41, 12, "Deleted Skirt", AT_OBJECT, 1);
        assert!(goes_with(&inv, id(40)).is_empty(), "the Trash");
        folder(&mut inv, 13, 1, -1, "Library Outfit");
        inv.folders.get_mut(&id(13)).expect("folder").library = true;
        item(&mut inv, 50, 13, "Library Top", AT_OBJECT, 6);
        item(&mut inv, 51, 13, "Library Skirt", AT_OBJECT, 1);
        assert!(goes_with(&inv, id(50)).is_empty(), "the Library");
        assert!(goes_with(&inv, id(99)).is_empty(), "an unknown item");
    }

    #[test]
    fn the_pieces_are_cached_per_inventory_generation() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Fatpack");
        for n in 0..50 {
            item(&mut inv, 100 + n, 10, &format!("Colour {n:02}"), AT_OBJECT, 6);
        }
        let groups = goes_with(&inv, id(100));
        assert_eq!(groups.iter().map(|g| g.items.len()).sum::<usize>(), 49, "all but the item itself");
        let mut cache = Cache::default();
        let boxes = unpack::index(&inv);
        let first = cache.get(&inv, &boxes, id(100));
        assert!(
            Arc::ptr_eq(&first, &cache.get(&inv, &boxes, id(100))),
            "not found again every frame"
        );
        inv.generation += 1;
        let again = cache.get(&inv, &boxes, id(100));
        assert!(!Arc::ptr_eq(&first, &again), "found again once the inventory changed");
        assert_eq!(*first, *again);
        // the boxes were read a moment after the change
        let read = unpack::index(&inv);
        assert!(
            !Arc::ptr_eq(&again, &cache.get(&inv, &read, id(100))),
            "found again with what is known now"
        );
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

    fn clothing(n: u128, name: &str, kind: u8) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_CLOTHING,
            flags_type: kind,
            copy: true,
            folders: Vec::new(),
        }
    }

    fn worn(list: &[(u128, u8)]) -> Vec<WornItem> {
        list.iter()
            .map(|(n, point)| WornItem {
                item: id(*n),
                point: *point,
                layer: 0,
            })
            .collect()
    }

    #[test]
    fn a_whole_set_swaps_only_the_places_it_fills_and_adds_the_rest() {
        let data = Data::default();
        let items = [
            object(2, "Mesh Body", 1),
            object(5, "Silk Blouse", 6),
            object(6, "Skinny Jeans", 1),
            object(8, "Gold Ring", 41),
            clothing(9, "Body Alpha", wt::ALPHA),
            clothing(20, "Kira Top", wt::SHIRT),
            object(21, "Kira Skirt", 1),
            object(22, "Kira Necklace", 3),
            clothing(23, "Kira Alpha", wt::ALPHA),
            clothing(24, "Kira Jacket", wt::JACKET),
        ];
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let outfit = worn(&[(2, 1), (5, 6), (6, 1), (8, 41), (9, 0)]);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &outfit,
            pinned: &pinned,
            info,
        };
        let set = board.wear_set(&ids(&[20, 21, 22, 23]), None).expect("set");
        assert_eq!(set.wear, ids(&[20, 21, 22, 23]));
        assert_eq!(
            set.remove,
            ids(&[5, 6]),
            "the top and the jeans; the ring and the body's alpha stay"
        );
        assert_eq!(set.replaced, vec![Place::Top, Place::Bottom]);
        let look = board.wear_look(&ids(&[20, 21, 22, 23]), false).expect("look");
        assert!(look.remove.contains(&id(8)), "a look worn whole swaps the jewellery too");

        let outfit = worn(&[(2, 1), (5, 6), (20, 0)]);
        let board = Worn {
            data: &data,
            worn: &outfit,
            pinned: &pinned,
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        let jacket = board.wear_set(&ids(&[20, 24]), None).expect("jacket");
        assert_eq!(jacket.wear, ids(&[24]));
        assert_eq!(jacket.remove, ids(&[5]), "a worn piece of the set stays on");
        assert_eq!(board.wear_set(&ids(&[20]), None), Err(Refusal::AlreadyOn));
    }

    /// A gift's products on cards: a top in two body versions with its
    /// alpha and a HUD, a skirt in two bulge sizes sharing the HUD.
    fn gift() -> Vec<variants::Group> {
        vec![
            variants::Group {
                members: ids(&[30, 31]),
                alphas: ids(&[32]),
                huds: ids(&[33]),
                ..Default::default()
            },
            variants::Group {
                members: ids(&[40, 41]),
                rows: vec![variants::Row {
                    label: "Bulge".into(),
                    kind: variants::RowKind::Size,
                    values: vec!["S".into(), "M".into()],
                }],
                picks: vec![vec![0], vec![1]],
                huds: ids(&[33]),
                ..Default::default()
            },
        ]
    }

    /// The card each piece of the gift goes with, as `Groups::card_of`
    /// reads it: the HUD of both with the first.
    fn card_of(id: Uuid) -> Option<usize> {
        match id.as_u128() {
            30..=33 => Some(0),
            40 | 41 => Some(1),
            _ => None,
        }
    }

    /// A card starts asking when it has a size to pick, as `variants::start`
    /// does, and puts on its first version with its alpha and HUDs.
    fn start(group: &variants::Group) -> variants::Start {
        variants::Start {
            asks: !group.rows.is_empty(),
            ..Default::default()
        }
    }

    fn put_on(group: &variants::Group, _: &variants::Choice) -> Vec<Uuid> {
        group
            .members
            .iter()
            .take(1)
            .chain(&group.alphas)
            .chain(&group.huds)
            .copied()
            .collect()
    }

    #[test]
    fn the_whole_set_wears_one_version_per_card_and_asks_for_the_sizes() {
        let cards = gift();
        // every version as the folder lists them, the alpha, a bracelet on no card, twice
        let parts = whole(&ids(&[30, 31, 32, 40, 41, 50, 50]), card_of);
        assert_eq!(
            parts,
            Whole {
                cards: vec![0, 1],
                loose: ids(&[50]),
            }
        );
        let nothing = HashSet::new();
        let plan = wearing(&parts, &cards, &nothing, start, put_on);
        assert_eq!(
            plan.items,
            ids(&[30, 32, 33, 50]),
            "one top with its alpha and HUD, never the second top"
        );
        assert_eq!(plan.asks, Some(1), "the skirt's size is asked");
        assert!(!complete(&parts, &cards, &nothing));
        let other_top: HashSet<Uuid> = ids(&[31]).into_iter().collect();
        let plan = wearing(&parts, &cards, &other_top, start, put_on);
        assert_eq!(plan.items, ids(&[50]), "a card with a version on stays as it is");
        assert_eq!(plan.asks, Some(1));
        let all_on: HashSet<Uuid> = ids(&[31, 41, 50]).into_iter().collect();
        assert!(complete(&parts, &cards, &all_on));
        assert_eq!(wearing(&parts, &cards, &all_on, start, put_on), Wearing::default());
        assert!(whole(&[], card_of).is_empty());
    }

    #[test]
    fn a_card_is_on_by_any_version_a_copy_or_the_users_own_variation() {
        let card = variants::Group {
            members: ids(&[1, 2]),
            copies: vec![(id(1), ids(&[3])), (id(6), ids(&[7]))],
            variations: vec![variants::Variation {
                folder: id(9),
                label: "My copy".into(),
                items: ids(&[4]),
            }],
            huds: ids(&[6]),
            ..Default::default()
        };
        // its HUD alone is not the card, and no copy of the HUD either
        for (n, on) in [(1, true), (2, true), (3, true), (4, true), (5, false), (6, false), (7, false)] {
            let worn: HashSet<Uuid> = ids(&[n]).into_iter().collect();
            assert_eq!(card_on(&card, &worn), on, "item {n}");
        }
    }
}
