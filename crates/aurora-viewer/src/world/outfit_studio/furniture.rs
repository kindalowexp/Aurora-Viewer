//! "Skip furniture by itself": the objects of the inventory the wardrobe
//! leaves out because they look like furniture, decoration or a rezzer
//! rather than something to wear. Aurora's own: the reference viewers show
//! every object in their outfit lists.
//!
//! A good guess, not a certainty: an inventory object only says the
//! attachment point it was last worn on (`flags & 0xff`, 0 when it never
//! was), and a mesh dress nobody tried on yet says 0 like a chair. So an
//! object is left out only when nothing speaks for it: a coalesced object
//! (several objects taken together) always, since the simulator refuses to
//! attach it; any other only when it has no saved point, the Studio never
//! saw it worn, the user never sorted it, and its name and folder say so.
//! When in doubt the object stays. Clothing and body parts are never
//! judged.
//!
//! The words are read first (`furniture_words`): a builder's tool
//! ("Updater") and a part of a build ("Object", "kx_board_row_a") go, a
//! strong word of a wearable ("dress", "Maitreya") stays wherever it lies,
//! and a weak one ("top", "hand") stays unless a hard furniture word stands
//! beside it ("Hand Mirror") or it lies in a folder of decoration ("Home
//! Decor"), which leaves out all the rest it holds. The names of the
//! object's folder and of the one above speak for it the same way. Last its
//! folder's contents: clothing, a body part or an alpha beside it keeps
//! what has no furniture word. A HUD keeps it too, but only in a small
//! folder of the user's, one product's, or where enough objects are clothes
//! by name: one HUD among hundreds of things in "Objects" says nothing of
//! them.
//!
//! "This is wearable" (`ItemMeta::wearable`) keeps an object for
//! good, and the user can turn the whole guess off (`View::show_furniture`).
//! The hidden folders stay the sure way to leave out a whole furniture
//! folder. The boxes and unpackers clothes come in have a rule of their own
//! (`unpack`) and are never judged here, so that one still to unpack stays
//! in sight. Only names, kinds and flags are read: nothing is written to the
//! inventory.

use super::furniture_words::{Wearable, names_decor, says};
use super::unpack::{self, Index, file_name};
use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, Data, is_hud_point};
use crate::world::appearance;
use crate::world::inventory::{Inventory, actions};
use aurora_net::inventory::InvItem;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

const AT_LINK: i32 = 24;
const FT_TRASH: i32 = 14;

/// The most objects a folder holds whose HUD speaks for all of them: one
/// product with its colours and sizes, not a pile.
const SMALL_FOLDER: usize = 24;
/// In a bigger folder a HUD speaks for the others when at least one object
/// in this many is clothes by its name.
const DRESSED_SHARE: usize = 10;
/// How far up a folder's parents are read; a broken inventory may hold a
/// ring of folders.
const MAX_DEPTH: usize = 32;

/// What the guess reads of one object, gathered by the caller.
#[derive(Clone, Copy, Debug, Default)]
pub struct Object<'a> {
    pub name: &'a str,
    /// The attachment point saved with it, 0 when it was never worn.
    pub saved_point: u8,
    /// It holds several objects (II_FLAGS_OBJECT_HAS_MULTIPLE_ITEMS).
    pub coalesced: bool,
    /// Worn now, or counted worn by the Studio once (`ItemMeta::wear_count`).
    pub seen_worn: bool,
    /// The user said "This is wearable" (`ItemMeta::wearable`).
    pub wearable: bool,
    /// The user sorted it by hand: a favourite, a place or a category.
    pub sorted: bool,
    /// Its own folder holds clothing, a body part or an alpha, or a HUD that
    /// speaks for it (`folder_facts`).
    pub folder_wearables: bool,
    /// How its folder's name, or else the parent folder's, reads like
    /// something to wear ("Ribbed Top [Legacy]").
    pub folder_reads: Wearable,
    /// It lies in or below a folder of decoration ("Home Decor").
    pub decor_folder: bool,
}

impl Object<'_> {
    /// Kept whatever its folder holds: worn, or chosen by the user. The
    /// cheap reasons, read before the folder is.
    fn kept_anyway(&self) -> bool {
        !self.coalesced && (self.wearable || self.sorted || self.seen_worn || self.saved_point != 0)
    }
}

/// Whether the wardrobe leaves the object out as probably furniture: a
/// coalesced one always; any other only when nothing speaks for it (the
/// module's rule).
pub fn probably_furniture(o: &Object) -> bool {
    if o.coalesced {
        return true;
    }
    if o.kept_anyway() {
        return false;
    }
    let name = says(o.name);
    if name.tool || name.part {
        return true;
    }
    let weak = match name.wearable {
        Wearable::Strong => return false,
        Wearable::Weak => true,
        Wearable::No => false,
    };
    // no store names a product like a file
    if !weak && file_name(o.name) {
        return true;
    }
    if (weak && !name.hard && !o.decor_folder) || o.folder_reads == Wearable::Strong {
        return false;
    }
    if weak || o.decor_folder {
        return true;
    }
    if o.folder_reads == Wearable::Weak {
        return false;
    }
    name.hard || name.soft || !o.folder_wearables
}

/// What the guess reads of a folder, once per folder in a build.
#[derive(Clone, Copy, Debug, Default)]
struct FolderFacts {
    /// It holds clothing, a body part or an alpha, or a HUD that speaks for
    /// the objects beside it (links followed).
    wearables: bool,
    /// How its name, or else its parent's, reads like something to wear; the
    /// user's own folders only, as `inventory::item_info` reads them. All
    /// that lies below an "#attachments" reads so.
    reads: Wearable,
    /// It lies in or below a folder of decoration.
    decor: bool,
}

/// The item itself, or the one a link stands for.
fn original<'a>(inv: &'a Inventory, it: &'a InvItem) -> Option<&'a InvItem> {
    if it.asset_type == AT_LINK {
        inv.items.get(&it.asset_id)
    } else {
        Some(it)
    }
}

fn on_hud_point(it: &InvItem) -> bool {
    it.asset_type == AT_OBJECT && is_hud_point((it.flags & 0xff) as u8)
}

fn folder_facts(inv: &Inventory, folder: Uuid) -> FolderFacts {
    let Some(f) = inv.folders.get(&folder) else {
        return FolderFacts::default();
    };
    let own = f.info.type_default == -1;
    let items = || f.items.iter().filter_map(|id| inv.items.get(id)).filter(|it| it.parent == folder);
    // clothing (alphas included) or a body part
    let clothing = items()
        .filter_map(|it| original(inv, it))
        .any(|it| matches!(it.asset_type, AT_CLOTHING | AT_BODYPART));
    let hud = || items().filter_map(|it| original(inv, it)).any(on_hud_point);
    let small = || own && items().filter(|it| it.asset_type == AT_OBJECT).count() <= SMALL_FOLDER;
    let dressed = || {
        let (mut all, mut clothes) = (0, 0);
        for it in items().filter(|it| it.asset_type == AT_OBJECT && !on_hud_point(it)) {
            all += 1;
            clothes += usize::from(says(&it.name).wearable == Wearable::Strong);
        }
        all > 0 && clothes * DRESSED_SHARE >= all
    };
    // the folder and its parent, then those above for decoration only; the
    // user's own folders
    let (mut reads, mut decor) = (Wearable::No, false);
    let mut at = folder;
    for step in 0..MAX_DEPTH {
        let Some(f) = inv.folders.get(&at) else {
            break;
        };
        if f.info.type_default == -1 {
            if step < 2 && reads == Wearable::No {
                reads = says(&f.info.name).wearable;
            }
            decor = decor || names_decor(&f.info.name);
            // "#attachments": the user's own word for things to wear
            let plain = f.info.name.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            if matches!(plain.as_str(), "attachment" | "attachments") {
                reads = Wearable::Strong;
            }
        }
        at = f.info.parent;
    }
    FolderFacts {
        wearables: clothing || (hud() && (small() || dressed())),
        reads,
        decor,
    }
}

/// What the Studio's data and the worn outfit say of an object; its
/// folder still to read.
fn object<'a>(data: &Data, worn: &HashSet<Uuid>, it: &'a InvItem) -> Object<'a> {
    let meta = data.items.get(&it.id);
    Object {
        name: &it.name,
        saved_point: (it.flags & 0xff) as u8,
        coalesced: appearance::coalesced(it),
        seen_worn: worn.contains(&it.id) || meta.is_some_and(|m| m.wear_count > 0 || m.last_worn.is_some()),
        wearable: meta.is_some_and(|m| m.wearable),
        sorted: meta.is_some_and(|m| m.favorite || m.place.is_some() || !m.categories.is_empty()),
        folder_wearables: false,
        folder_reads: Wearable::No,
        decor_folder: false,
    }
}

impl Object<'_> {
    fn with_folder(mut self, facts: FolderFacts) -> Self {
        self.folder_wearables = facts.wearables;
        self.folder_reads = facts.reads;
        self.decor_folder = facts.decor;
        self
    }
}

/// Every object of the inventory the wardrobe leaves out as probably
/// furniture, outside the Library and the Trash; none while the user shows
/// furniture. One walk over the items, each folder read once.
pub fn hidden(inv: &Inventory, data: &Data, worn: &HashSet<Uuid>) -> HashSet<Uuid> {
    let mut guess = Guess::new(inv, data, worn);
    inv.items.values().filter(|it| guess.leaves_out(it)).map(|it| it.id).collect()
}

/// The question of `hidden` for single items, for who needs only a few of
/// them (`copies`): each folder is read once.
pub(super) struct Guess<'a> {
    inv: &'a Inventory,
    data: &'a Data,
    worn: &'a HashSet<Uuid>,
    boxes: Arc<Index>,
    trash: Option<Uuid>,
    folders: HashMap<Uuid, FolderFacts>,
}

impl<'a> Guess<'a> {
    pub(super) fn new(inv: &'a Inventory, data: &'a Data, worn: &'a HashSet<Uuid>) -> Self {
        Self {
            inv,
            data,
            worn,
            boxes: unpack::index(inv),
            trash: appearance::system_folder(inv, FT_TRASH),
            folders: HashMap::new(),
        }
    }

    pub(super) fn leaves_out(&mut self, it: &InvItem) -> bool {
        let inv = self.inv;
        if self.data.view.show_furniture || it.asset_type != AT_OBJECT {
            return false;
        }
        let o = object(self.data, self.worn, it);
        // most worn things stop here, before their folder is read; a box or
        // an unpacker, unpacked or not, is the box rule's (`unpack`)
        if o.kept_anyway() || self.boxes.any_box(self.data, it) {
            return false;
        }
        let facts = *self.folders.entry(it.parent).or_insert_with(|| folder_facts(inv, it.parent));
        probably_furniture(&o.with_folder(facts))
            && !actions::library(inv, it.id)
            && !self.trash.is_some_and(|folder| actions::under(inv, it.id, folder))
    }
}

/// What the guess alone says of the object `id`, "This is wearable" left
/// aside: the item's menu offers that choice only where the guess hides
/// it. False for a coalesced object, which no choice makes wearable, for
/// a box (`unpack`), for anything but an object, and while the user shows
/// furniture. `boxes`: what the inventory says of the boxes.
pub fn guessed(inv: &Inventory, data: &Data, worn: &HashSet<Uuid>, boxes: &Index, id: Uuid) -> bool {
    if data.view.show_furniture {
        return false;
    }
    let Some(it) = inv.items.get(&id).filter(|it| it.asset_type == AT_OBJECT) else {
        return false;
    };
    let o = Object {
        wearable: false,
        ..object(data, worn, it)
    };
    !o.coalesced && !o.kept_anyway() && !boxes.any_box(data, it) && probably_furniture(&o.with_folder(folder_facts(inv, it.parent)))
}

impl Data {
    /// Keeps an object in the wardrobe for good, whatever the furniture
    /// guess says ("This is wearable"), or leaves it to the guess again.
    pub fn set_wearable(&mut self, item: Uuid, on: bool) {
        if let Some(meta) = self.meta_mut(item) {
            meta.wearable = on;
        }
        self.prune(item);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ItemMeta, wt};
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::InvFolder;

    const COALESCED: u32 = crate::ui::inventory::OBJECT_HAS_MULTIPLE_ITEMS;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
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

    /// The root (1), Objects (2), Trash (3), and the user's folders
    /// "Home Decor" (10, objects only) and "Party Look" (11, with clothing).
    fn inventory() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 6, "Objects");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 10, 1, -1, "Home Decor");
        folder(&mut inv, 11, 1, -1, "Party Look");
        item(&mut inv, 30, 11, "Party Alpha", AT_CLOTHING, u32::from(wt::ALPHA));
        inv
    }

    fn judged(inv: &Inventory, data: &Data, n: u128) -> bool {
        hidden(inv, data, &HashSet::new()).contains(&id(n))
    }

    #[test]
    fn a_coalesced_object_is_always_left_out() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Living room", AT_OBJECT, COALESCED);
        item(&mut inv, 21, 11, "Satin Dress set", AT_OBJECT, COALESCED | 5);
        let data = Data::default();
        assert!(judged(&inv, &data, 20));
        assert!(judged(&inv, &data, 21), "a coalesced object cannot be worn, whatever its name");
        assert!(
            !guessed(&inv, &data, &HashSet::new(), &unpack::index(&inv), id(20)),
            "no choice makes it wearable"
        );
    }

    #[test]
    fn a_never_worn_chair_in_a_decor_folder_is_left_out() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Oak Chair", AT_OBJECT, 0);
        item(&mut inv, 21, 10, "Oak", AT_OBJECT, 0);
        // beside clothing only its name gives it away
        item(&mut inv, 22, 11, "Bar Stool (LI 2)", AT_OBJECT, 0);
        item(&mut inv, 23, 11, "Glitter", AT_OBJECT, 0);
        let data = Data::default();
        assert!(judged(&inv, &data, 20));
        assert!(judged(&inv, &data, 21), "a folder with nothing to wear in it");
        assert!(judged(&inv, &data, 22), "a furniture word beside clothing");
        assert!(!judged(&inv, &data, 23), "beside clothing and named like nothing: kept");
        assert!(guessed(&inv, &data, &HashSet::new(), &unpack::index(&inv), id(20)));
    }

    #[test]
    fn a_never_worn_dress_without_a_saved_point_stays() {
        let mut inv = inventory();
        item(&mut inv, 20, 11, "Satin Dress", AT_OBJECT, 0);
        item(&mut inv, 21, 10, "Ribbed Top - Maitreya", AT_OBJECT, 0);
        folder(&mut inv, 12, 1, -1, "Jeans [Legacy]");
        item(&mut inv, 22, 12, "Main piece", AT_OBJECT, 0);
        item(&mut inv, 23, 10, "Shoe Rack", AT_OBJECT, 0);
        let data = Data::default();
        assert!(!judged(&inv, &data, 20), "its name and its folder speak for it");
        assert!(!judged(&inv, &data, 21), "a wearable word, even among decor");
        assert!(!judged(&inv, &data, 22), "its folder names a body");
        assert!(!judged(&inv, &data, 23), "in doubt it stays");
        assert!(!guessed(&inv, &data, &HashSet::new(), &unpack::index(&inv), id(20)));
    }

    #[test]
    fn an_object_with_a_saved_point_or_seen_worn_stays() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Floor Lamp", AT_OBJECT, 2);
        item(&mut inv, 21, 10, "Oak Chair", AT_OBJECT, 0);
        item(&mut inv, 22, 10, "Old Sofa", AT_OBJECT, 0);
        item(&mut inv, 23, 10, "Pouf", AT_OBJECT, 0);
        let mut data = Data::default();
        data.items.insert(
            id(21),
            ItemMeta {
                wear_count: 1,
                ..Default::default()
            },
        );
        data.set_favorite(id(23), true);
        let worn: HashSet<Uuid> = [id(22)].into_iter().collect();
        let set = hidden(&inv, &data, &worn);
        assert!(!set.contains(&id(20)), "worn on the skull once");
        assert!(!set.contains(&id(21)), "the Studio saw it worn");
        assert!(!set.contains(&id(22)), "worn now");
        assert!(!set.contains(&id(23)), "a favourite of the user's");
    }

    #[test]
    fn this_is_wearable_keeps_it_for_good() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Oak Chair", AT_OBJECT, 0);
        let mut data = Data::default();
        data.set_wearable(id(20), true);
        assert!(!judged(&inv, &data, 20));
        assert!(
            guessed(&inv, &data, &HashSet::new(), &unpack::index(&inv), id(20)),
            "the menu still offers to undo it"
        );
        assert!(data.items.get(&id(20)).is_some_and(|m| m.wearable && !m.is_empty()));
        data.set_wearable(id(20), false);
        assert!(judged(&inv, &data, 20));
        assert!(!data.items.contains_key(&id(20)), "an entry with nothing left is dropped");
    }

    #[test]
    fn with_the_switch_off_nothing_is_left_out() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Oak Chair", AT_OBJECT, 0);
        item(&mut inv, 21, 10, "Living room", AT_OBJECT, COALESCED);
        let mut data = Data::default();
        assert_eq!(hidden(&inv, &data, &HashSet::new()).len(), 2);
        data.view.show_furniture = true;
        assert!(hidden(&inv, &data, &HashSet::new()).is_empty());
        assert!(!guessed(&inv, &data, &HashSet::new(), &unpack::index(&inv), id(20)));
    }

    #[test]
    fn an_older_file_skips_furniture_and_a_choice_is_kept() {
        let older: Data = serde_json::from_str(r#"{"format":"aurora-outfit-studio","version":1}"#).expect("parse");
        assert!(!older.view.show_furniture, "the skip is on");
        let text = serde_json::to_string(&Data::default()).expect("json");
        assert!(!text.contains("show_furniture"), "left out of the file at its default");
        let mut marked = Data::default();
        marked.set_wearable(id(20), true);
        let back: Data = serde_json::from_str(&serde_json::to_string(&marked).expect("json")).expect("parse");
        assert!(back.items.get(&id(20)).is_some_and(|m| m.wearable));
    }

    #[test]
    fn clothing_body_parts_and_the_trash_are_never_judged() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Chair Shirt", AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 21, 10, "Bed Shape", AT_BODYPART, u32::from(wt::SHAPE));
        item(&mut inv, 22, 3, "Oak Chair", AT_OBJECT, 0);
        let set = hidden(&inv, &Data::default(), &HashSet::new());
        assert!(set.is_empty(), "{set:?}");
    }

    #[test]
    fn a_hud_or_a_link_to_clothing_counts_for_its_folder() {
        let mut inv = inventory();
        folder(&mut inv, 12, 1, -1, "Kira");
        item(&mut inv, 20, 12, "Kira Main", AT_OBJECT, 0);
        item(&mut inv, 21, 12, "Kira Texture Changer", AT_OBJECT, 33);
        folder(&mut inv, 13, 1, -1, "Mira");
        item(&mut inv, 22, 13, "Mira Main", AT_OBJECT, 0);
        inv.items.insert(
            id(23),
            InvItem {
                id: id(23),
                parent: id(13),
                name: "Party Alpha".into(),
                asset_type: AT_LINK,
                asset_id: id(30),
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(13)) {
            f.items.push(id(23));
        }
        let data = Data::default();
        assert!(!judged(&inv, &data, 20), "a HUD beside it");
        assert!(!judged(&inv, &data, 22), "a link to an alpha beside it");
    }

    /// Whether each name of one folder is left out, a never worn object each.
    fn left_out<'a>(inv: &mut Inventory, parent: u128, names: &[&'a str]) -> Vec<&'a str> {
        for (at, name) in (0..).zip(names) {
            item(inv, 1000 + at, parent, name, AT_OBJECT, 0);
        }
        let set = hidden(inv, &Data::default(), &HashSet::new());
        (0..)
            .zip(names)
            .filter(|(at, _)| set.contains(&id(1000 + at)))
            .map(|(_, name)| *name)
            .collect()
    }

    #[test]
    fn a_hud_speaks_for_a_small_folder() {
        let mut inv = inventory();
        folder(&mut inv, 12, 1, -1, "Velvet Set");
        item(&mut inv, 20, 12, "Velvet Changer", AT_OBJECT, 33);
        assert_eq!(left_out(&mut inv, 12, &["Velvet Main", "Velvet Boulder 2"]), ["Velvet Boulder 2"]);
        // the system's "Objects" is a pile, however little lies in it
        let mut inv = inventory();
        item(&mut inv, 20, 2, "Velvet Changer", AT_OBJECT, 33);
        assert_eq!(left_out(&mut inv, 2, &["Velvet Main", "Cog Main"]), ["Velvet Main", "Cog Main"]);
    }

    #[test]
    fn in_a_big_folder_a_hud_speaks_only_among_clothes() {
        let pile = |clothes: u128| {
            let mut inv = inventory();
            folder(&mut inv, 12, 1, -1, "Mixed Pile");
            item(&mut inv, 20, 12, "Works Panel", AT_OBJECT, 33);
            for n in 0..24 {
                item(&mut inv, 100 + n, 12, "Gizmo", AT_OBJECT, 0);
            }
            for n in 0..clothes {
                item(&mut inv, 200 + n, 12, "Satin Dress", AT_OBJECT, 0);
            }
            inv
        };
        // a work folder: only what its own name speaks for stays
        assert_eq!(left_out(&mut pile(0), 12, &["Cog Main", "Lace Garter", "Resin Top"]), ["Cog Main"]);
        // enough clothes among them, by their names: a pile of both
        let names = ["Ostrava (Black)", "Ostrava Chair", "Ostrava High Score Board"];
        assert_eq!(left_out(&mut pile(3), 12, &names), names[1..], "3 of 30");
        assert_eq!(left_out(&mut pile(2), 12, &names), names, "2 of 29");
    }

    #[test]
    fn a_folder_of_decoration_keeps_only_clear_wearables() {
        let mut inv = inventory();
        folder(&mut inv, 12, 1, -1, "#decor #garden");
        folder(&mut inv, 13, 12, -1, "Misc");
        item(&mut inv, 20, 13, "Misc Panel", AT_OBJECT, 33);
        let names = ["Rose Statuette", "Skeleton Hand B", "Velvet Gloves", "Stone Book (Legacy)"];
        assert_eq!(left_out(&mut inv, 13, &names), ["Rose Statuette", "Skeleton Hand B"]);
        // a folder that names clothes besides is none, nor is what it holds
        folder(&mut inv, 14, 12, -1, "Eye Decor (wear me)");
        assert!(left_out(&mut inv, 14, &["Left", "Right"]).is_empty());
    }

    #[test]
    fn the_folder_names_of_a_broken_inventory_are_read_to_an_end() {
        let mut inv = inventory();
        folder(&mut inv, 12, 13, -1, "Decor A");
        folder(&mut inv, 13, 12, -1, "Velvet Dress");
        let facts = folder_facts(&inv, id(12));
        assert!(facts.decor);
        assert_eq!(facts.reads, Wearable::Strong, "the parent's name, its own says nothing");
    }

    #[test]
    fn beside_clothing_a_hard_furniture_word_beats_a_weak_wearable_one() {
        let furniture = [
            "Neon Pursuit Arcade",
            "Lounge Sofa Top Cover",
            "Crystal Hand Mirror",
            "Heart Rug (wear me)",
            "Hex Top Winners Board",
        ];
        assert_eq!(left_out(&mut inventory(), 11, &furniture), furniture);
        let worn = [
            "Neon Bunnysuit",
            "Space Suit",
            "Lounge Sofa Dress",
            "Skeleton Hand",
            "Boulder Boots",
            "Garden Heels",
            "Christmas Tree Nails",
            "Moss Short - Blue",
            "Skate Board Deluxe",
            "Handheld Skateboard Prop",
        ];
        assert!(left_out(&mut inventory(), 11, &worn).is_empty());
        // with nothing but objects beside them
        assert_eq!(left_out(&mut inventory(), 10, &["Boulder Boots", "Mina Bindi", "Cog"]), ["Cog"]);
    }

    #[test]
    fn tools_and_parts_of_a_build_are_left_out_beside_clothing() {
        let parts = [
            "Head Tool - Updater",
            "Update My Vela",
            "Vela Link Helper (rezz)",
            "Object",
            "prim2-mesh",
            "bg7",
            "kx_board_row_a",
            "kx_unpack_lid",
        ];
        assert_eq!(left_out(&mut inventory(), 11, &parts), parts);
        let worn = ["kx_dress_main", "kx_cat_ears", "KX_Main", "Mesh Lace Harness", "BG Sling", "Kx_lid"];
        assert!(left_out(&mut inventory(), 11, &worn).is_empty());
    }

    #[test]
    fn what_the_user_said_or_wore_beats_every_name() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Object", AT_OBJECT, 6);
        item(&mut inv, 21, 10, "Head Tool - Updater", AT_OBJECT, 0);
        item(&mut inv, 22, 10, "kx_board_row_a", AT_OBJECT, 0);
        let mut data = Data::default();
        data.set_wearable(id(21), true);
        data.set_favorite(id(22), true);
        assert!(hidden(&inv, &data, &HashSet::new()).is_empty());
        assert!(
            guessed(&inv, &data, &HashSet::new(), &unpack::index(&inv), id(21)),
            "the menu still offers to undo it"
        );
    }

    #[test]
    fn what_lies_under_the_users_attachments_is_worn() {
        let mut inv = inventory();
        folder(&mut inv, 12, 1, -1, "#attachments");
        folder(&mut inv, 13, 12, -1, "#etc");
        folder(&mut inv, 14, 13, -1, "Vela Windmill Gift");
        let names = ["Vela Windmill 1 (Add Me)", "Vela Candle"];
        assert!(left_out(&mut inv, 14, &names).is_empty(), "at any depth");
        assert_eq!(left_out(&mut inv, 14, &["Head Tool - Updater"]).len(), 1, "a tool is still one");
        // only a folder called just that
        folder(&mut inv, 15, 1, -1, "House attachments");
        folder(&mut inv, 16, 15, -1, "#etc");
        assert_eq!(left_out(&mut inv, 16, &names), names);
    }

    #[test]
    fn a_garment_never_worn_stays_in_sight_by_its_word() {
        let garments = [
            "Vela Parka",
            "Knit Pullover",
            "Vela Tanktop",
            "Vela Bolero",
            "Vela Shrug",
            "Vela Robe",
            "Vela Nightgown",
            "Vela Leotard",
            "Vela Yukata",
            "Vela Sarong",
            "Vela Culottes",
            "Swim Trunks",
            "Flip Flops",
            "Wooden Clogs",
            "Vela Booties",
            "Vela Stompers",
            "Vela Pigtails",
            "Vela Boxers",
            "Vela Briefs",
            "Vela Knickers",
            "Vela Jockstrap",
            "Vela Pasties",
            "Vela Fishnets",
            "Vela Socken",
            "Vela Strümpfe",
            "Vela Eyelashes",
            "Vela Halo",
            "Vela Holster",
        ];
        assert!(left_out(&mut inventory(), 2, &garments).is_empty());
        let props = [
            "Halo Lamp",
            "Tree Trunks",
            "Pasties on a Table",
            "Fish Tank",
            "Vela Blueprint Poster",
        ];
        assert_eq!(left_out(&mut inventory(), 2, &props), props);
    }

    #[test]
    fn a_single_item_is_judged_as_the_whole_inventory_is() {
        let mut inv = inventory();
        item(&mut inv, 20, 10, "Oak Chair", AT_OBJECT, 0);
        item(&mut inv, 21, 10, "Oak Chair", AT_OBJECT, 6);
        item(&mut inv, 22, 10, "Juniper Dress", AT_OBJECT, 0);
        item(&mut inv, 23, 10, "Oak Chair", AT_CLOTHING, 0);
        let none = HashSet::new();
        let mut data = Data::default();
        for shown in [false, true] {
            data.view.show_furniture = shown;
            let all = hidden(&inv, &data, &none);
            assert_eq!(all, (!shown).then_some(id(20)).into_iter().collect::<HashSet<_>>());
            let mut guess = Guess::new(&inv, &data, &none);
            for it in inv.items.values() {
                assert_eq!(guess.leaves_out(it), all.contains(&it.id), "{}", it.name);
            }
        }
    }
}
