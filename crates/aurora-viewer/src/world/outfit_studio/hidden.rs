//! Folders and cards hidden from the Studio (Aurora's own; none of the
//! reference viewers has the Studio): a folder the user never wears from
//! (furniture, a store's boxes, a building kit) leaves the wardrobe with
//! every folder under it, at any depth; a card hidden on its own leaves it
//! with every item it stands for, the rest of its folder staying. The
//! Library and the Trash are left out by the wardrobe itself
//! (`ui::outfit_studio::wardrobe_items`), whatever these lists hold.
//!
//! The lists are kept in the Studio's own file on this computer
//! (`Data::hidden_folders` by folder id, `Data::hidden_cards` by item ids):
//! nothing is written to the inventory, so everything keeps its name and
//! place for every viewer (AGENTS.md, "No data of our own in shared
//! places"). A folder or a card that is no longer in the inventory stays
//! listed until the user removes it: the inventory may simply not have
//! loaded it yet.

use super::Data;
use crate::world::inventory::{Inventory, actions};
use std::collections::{BTreeSet, HashMap, HashSet};
use uuid::Uuid;

/// The folders the file keeps hidden at most.
pub const MAX_HIDDEN: usize = 500;
/// The cards the file keeps hidden at most.
pub const MAX_HIDDEN_CARDS: usize = 1000;
const FT_TRASH: i32 = 14;
/// How many of a folder's parents its line in the list names.
const PATH_DEPTH: usize = 3;

impl Data {
    /// Hides `folder`, and so everything under it, from the Studio, or
    /// shows it again.
    pub fn set_folder_hidden(&mut self, folder: Uuid, hidden: bool) {
        if !hidden {
            self.hidden_folders.remove(&folder);
        } else if !folder.is_nil() && self.hidden_folders.len() < MAX_HIDDEN {
            self.hidden_folders.insert(folder);
        }
    }

    /// Hides one card from the wardrobe by the items it stands for, the one
    /// it shows first: its versions, extras, HUDs and copies go with it. A
    /// card hidden before that holds nothing more gives way to it.
    pub fn hide_card(&mut self, items: &[Uuid]) {
        let card = one_each(items);
        if card.is_empty() {
            return;
        }
        self.hidden_cards.retain(|old| !old.iter().all(|id| card.contains(id)));
        if self.hidden_cards.len() < MAX_HIDDEN_CARDS {
            self.hidden_cards.push(card);
        }
    }

    /// Shows the hidden card that holds `item` again.
    pub fn show_card(&mut self, item: Uuid) {
        self.hidden_cards.retain(|card| !card.contains(&item));
    }

    /// Whether `item` is on a card the user hid.
    pub fn card_hidden(&self, item: Uuid) -> bool {
        self.hidden_cards.iter().any(|card| card.contains(&item))
    }

    /// Every item of the hidden cards: what the wardrobe leaves out, asked
    /// for once per list rather than item by item (`card_hidden`).
    pub fn hidden_card_items(&self) -> HashSet<Uuid> {
        self.hidden_cards.iter().flatten().copied().collect()
    }
}

/// `items` without the nil id, each once, in their order.
fn one_each(items: &[Uuid]) -> Vec<Uuid> {
    let mut seen = HashSet::new();
    items.iter().copied().filter(|id| !id.is_nil() && seen.insert(*id)).collect()
}

/// Bounds the hidden cards read from the file (`Data::sanitize`), the
/// oldest kept.
pub fn sanitize_cards(cards: &mut Vec<Vec<Uuid>>) {
    for card in cards.iter_mut() {
        *card = one_each(card);
    }
    cards.retain(|card| !card.is_empty());
    cards.truncate(MAX_HIDDEN_CARDS);
}

/// Bounds the list read from the file (`Data::sanitize`).
pub fn sanitize(hidden: &mut BTreeSet<Uuid>) {
    hidden.remove(&Uuid::nil());
    while hidden.len() > MAX_HIDDEN {
        hidden.pop_last();
    }
}

/// A folder the user may hide: one of their own, outside the Library and
/// the Trash. The inventory's system folders (Objects, Clothing, the
/// Trash…), its root and saved looks keep a type of their own
/// (`type_default`) and stay: hiding Objects would empty the wardrobe.
pub fn can_hide(inv: &Inventory, folder: Uuid) -> bool {
    inv.folders.get(&folder).is_some_and(|f| f.info.type_default == -1 && !f.library)
        && folder != inv.root
        && folder != inv.lib_root
        && !actions::in_type(inv, folder, FT_TRASH)
}

/// The hidden folder that hides `id` (an item or a folder): itself or the
/// nearest of its parents in the list; none when it shows.
pub fn hidden_by(inv: &Inventory, id: Uuid, hidden: &BTreeSet<Uuid>) -> Option<Uuid> {
    if hidden.is_empty() {
        return None;
    }
    actions::ancestors(inv, id).find(|a| hidden.contains(a))
}

/// Whether the Studio leaves `id` (an item or a folder) out: it is a
/// hidden folder or lies under one, at any depth. One walk up the folders;
/// a whole list asks `hidden_tree` once instead.
pub fn is_hidden(inv: &Inventory, id: Uuid, hidden: &BTreeSet<Uuid>) -> bool {
    hidden_by(inv, id, hidden).is_some()
}

/// Every folder the Studio leaves out: the hidden ones and all the folders
/// under them. Each folder's way up is walked once, the answer kept for
/// every folder met on it, so the whole inventory costs one pass; nothing
/// at all while no folder is hidden. Read from the folders' parents, not
/// their lists of children, which may lag behind a move.
pub fn hidden_tree(inv: &Inventory, hidden: &BTreeSet<Uuid>) -> HashSet<Uuid> {
    if hidden.is_empty() {
        return HashSet::new();
    }
    let mut known: HashMap<Uuid, bool> = HashMap::with_capacity(inv.folders.len());
    let mut way: Vec<Uuid> = Vec::new();
    for &start in inv.folders.keys() {
        way.clear();
        let mut answer = false;
        for at in actions::ancestors(inv, start) {
            if let Some(&seen) = known.get(&at) {
                answer = seen;
                break;
            }
            way.push(at);
            if hidden.contains(&at) {
                answer = true;
                break;
            }
        }
        // everything on the way lies under where the walk stopped
        for at in way.drain(..) {
            known.insert(at, answer);
        }
    }
    known.into_iter().filter_map(|(id, under)| under.then_some(id)).collect()
}

/// A line of the list of hidden folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub folder: Uuid,
    /// None for a folder the inventory does not hold (deleted, or not
    /// loaded yet).
    pub name: Option<String>,
    /// The names of its nearest parents, the highest first, without the
    /// inventory's root: which "Furniture" it is when two are hidden.
    pub path: Vec<String>,
}

/// The hidden folders as the Studio lists them: by name, the missing ones
/// last.
pub fn listed(inv: &Inventory, hidden: &BTreeSet<Uuid>) -> Vec<Listed> {
    let mut list: Vec<Listed> = hidden
        .iter()
        .map(|&folder| {
            let name = inv.folders.get(&folder).map(|f| f.info.name.clone());
            let mut path: Vec<String> = actions::ancestors(inv, folder)
                .skip(1)
                .take_while(|id| *id != inv.root && *id != inv.lib_root)
                .filter_map(|id| inv.folders.get(&id).map(|f| f.info.name.clone()))
                .take(PATH_DEPTH)
                .collect();
            path.reverse();
            Listed { folder, name, path }
        })
        .collect();
    list.sort_by(|a, b| match (&a.name, &b.name) {
        (Some(x), Some(y)) => crate::natural_order::cmp_folded(x, y).then_with(|| a.folder.cmp(&b.folder)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.folder.cmp(&b.folder),
    });
    list
}

#[cfg(test)]
mod tests {
    use super::super::{AT_CLOTHING, AT_OBJECT, wt};
    use super::*;
    use crate::world::appearance::{FT_MY_OUTFITS, FT_OUTFIT};
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::InvFolder;
    use aurora_net::inventory::InvItem;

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

    /// The root (1), Objects (2), Trash (3), My Outfits (4); under Objects
    /// a furniture folder (10) with its Chairs (11) and their Kitchen (12),
    /// and a clothes folder (20).
    fn inventory() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 6, "Objects");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 4, 1, FT_MY_OUTFITS, "My Outfits");
        folder(&mut inv, 10, 2, -1, "Furniture");
        folder(&mut inv, 11, 10, -1, "Chairs");
        folder(&mut inv, 12, 11, -1, "Kitchen");
        folder(&mut inv, 20, 2, -1, "Kira Outfit");
        item(&mut inv, 100, 10, "Sofa", AT_OBJECT, 0);
        item(&mut inv, 110, 11, "Armchair", AT_OBJECT, 0);
        item(&mut inv, 120, 12, "Stool", AT_OBJECT, 0);
        item(&mut inv, 200, 20, "Kira Top", AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 201, 20, "Kira Boots", AT_OBJECT, 7);
        item(&mut inv, 300, 3, "Old Hat", AT_OBJECT, 2);
        inv
    }

    fn set(list: &[u128]) -> BTreeSet<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    fn shown_items(inv: &Inventory, hidden: &BTreeSet<Uuid>) -> Vec<Uuid> {
        let tree = hidden_tree(inv, hidden);
        let mut out: Vec<Uuid> = inv.items.values().filter(|it| !tree.contains(&it.parent)).map(|it| it.id).collect();
        out.sort();
        out
    }

    #[test]
    fn a_hidden_folder_hides_its_items_and_those_of_its_subfolders() {
        let inv = inventory();
        let hidden = set(&[10]);
        let tree = hidden_tree(&inv, &hidden);
        let want: HashSet<Uuid> = [10, 11, 12].map(id).into_iter().collect();
        assert_eq!(tree, want, "the folder and every folder under it");
        for n in [100, 110, 120, 11, 12, 10] {
            assert!(is_hidden(&inv, id(n), &hidden), "{n} lies under the hidden folder");
        }
        assert_eq!(hidden_by(&inv, id(120), &hidden), Some(id(10)));
        for n in [200, 201, 20, 2, 1] {
            assert!(!is_hidden(&inv, id(n), &hidden), "{n} shows");
        }
        assert_eq!(shown_items(&inv, &hidden), [200, 201, 300].map(id).to_vec());
        // a subfolder hidden alone leaves its parent's own items in sight
        let hidden = set(&[11]);
        assert_eq!(shown_items(&inv, &hidden), [100, 200, 201, 300].map(id).to_vec());
        assert_eq!(hidden_by(&inv, id(120), &hidden), Some(id(11)), "the nearest hidden folder");
        // nested hidden folders: the nearest one answers
        let hidden = set(&[10, 12]);
        assert_eq!(hidden_by(&inv, id(120), &hidden), Some(id(12)));
        assert_eq!(hidden_by(&inv, id(110), &hidden), Some(id(10)));
    }

    #[test]
    fn showing_a_folder_again_brings_its_items_back() {
        let inv = inventory();
        let mut data = Data::default();
        data.set_folder_hidden(id(10), true);
        assert_eq!(data.hidden_folders, set(&[10]));
        assert_eq!(shown_items(&inv, &data.hidden_folders), [200, 201, 300].map(id).to_vec());
        data.set_folder_hidden(id(10), false);
        assert!(data.hidden_folders.is_empty());
        assert!(hidden_tree(&inv, &data.hidden_folders).is_empty());
        assert_eq!(shown_items(&inv, &data.hidden_folders).len(), inv.items.len());
        // showing a folder that is not hidden changes nothing
        data.set_folder_hidden(id(20), false);
        assert!(data.hidden_folders.is_empty());
        data.set_folder_hidden(Uuid::nil(), true);
        assert!(data.hidden_folders.is_empty(), "never the nil id");
    }

    #[test]
    fn the_list_is_bounded_and_kept_in_the_file_only_while_it_holds_folders() {
        let mut data = Data::default();
        for n in 0..(MAX_HIDDEN as u128 + 10) {
            data.set_folder_hidden(id(1000 + n), true);
        }
        assert_eq!(data.hidden_folders.len(), MAX_HIDDEN);
        let mut read: BTreeSet<Uuid> = (0..(MAX_HIDDEN as u128 + 10)).map(|n| id(1000 + n)).collect();
        read.insert(Uuid::nil());
        sanitize(&mut read);
        assert_eq!(read.len(), MAX_HIDDEN);
        assert!(!read.contains(&Uuid::nil()));
        // an older file without the list reads as none hidden, and an empty
        // list writes nothing
        let empty = serde_json::to_string(&Data::default()).expect("json");
        assert!(!empty.contains("hidden_folders"), "{empty}");
        let mut data = Data::default();
        data.set_folder_hidden(id(10), true);
        let json = serde_json::to_string(&data).expect("json");
        assert!(json.contains("hidden_folders"), "{json}");
        let back: Data = serde_json::from_str(&json).expect("read back");
        assert_eq!(back.hidden_folders, set(&[10]));
    }

    #[test]
    fn a_hidden_card_leaves_with_all_its_items_and_comes_back_by_any_of_them() {
        let mut data = Data::default();
        data.hide_card(&[id(200), id(201), id(200), Uuid::nil()]);
        assert_eq!(data.hidden_cards, vec![vec![id(200), id(201)]], "each item once, never the nil id");
        assert!(data.card_hidden(id(201)) && !data.card_hidden(id(100)));
        data.hide_card(&[id(100)]);
        let all: HashSet<Uuid> = [100, 200, 201].map(id).into_iter().collect();
        assert_eq!(data.hidden_card_items(), all);
        // the same card found again with one more version: one entry
        data.hide_card(&[id(201), id(200), id(202)]);
        assert_eq!(data.hidden_cards, vec![vec![id(100)], vec![id(201), id(200), id(202)]]);
        data.show_card(id(202));
        assert_eq!(data.hidden_cards, vec![vec![id(100)]]);
        data.show_card(id(999));
        assert_eq!(data.hidden_cards.len(), 1, "no hidden card holds it");
        data.show_card(id(100));
        assert!(data.hidden_cards.is_empty());
        data.hide_card(&[]);
        data.hide_card(&[Uuid::nil()]);
        assert!(data.hidden_cards.is_empty());
        // its folder is no concern of a hidden card
        assert!(data.hidden_folders.is_empty());
    }

    #[test]
    fn the_hidden_cards_are_bounded_and_kept_in_the_file_only_while_there_are_some() {
        let mut data = Data::default();
        for n in 0..(MAX_HIDDEN_CARDS as u128 + 10) {
            data.hide_card(&[id(1000 + n)]);
        }
        assert_eq!(data.hidden_cards.len(), MAX_HIDDEN_CARDS);
        let mut read: Vec<Vec<Uuid>> = (0..(MAX_HIDDEN_CARDS as u128 + 10)).map(|n| vec![id(1000 + n)]).collect();
        read.insert(0, vec![Uuid::nil()]);
        read.insert(1, Vec::new());
        sanitize_cards(&mut read);
        assert_eq!(read.len(), MAX_HIDDEN_CARDS);
        assert_eq!(read[0], vec![id(1000)], "the empty ones are gone");
        let empty = serde_json::to_string(&Data::default()).expect("json");
        assert!(!empty.contains("hidden_cards"), "{empty}");
        let mut data = Data::default();
        data.hide_card(&[id(200), id(201)]);
        let json = serde_json::to_string(&data).expect("json");
        let back: Data = serde_json::from_str(&json).expect("read back");
        assert_eq!(back.hidden_cards, data.hidden_cards);
    }

    #[test]
    fn only_the_users_own_folders_can_be_hidden() {
        let mut inv = inventory();
        folder(&mut inv, 30, 4, FT_OUTFIT, "Party");
        folder(&mut inv, 31, 3, -1, "Thrown away");
        assert!(can_hide(&inv, id(10)));
        assert!(can_hide(&inv, id(11)), "a subfolder too");
        for (n, why) in [
            (1, "the root"),
            (2, "a system folder"),
            (3, "the Trash"),
            (4, "My Outfits"),
            (30, "a saved look"),
            (31, "a folder in the Trash"),
            (99, "a folder the inventory does not hold"),
        ] {
            assert!(!can_hide(&inv, id(n)), "{why}");
        }
        if let Some(f) = inv.folders.get_mut(&id(10)) {
            f.library = true;
        }
        assert!(!can_hide(&inv, id(10)), "a Library folder");
    }

    #[test]
    fn the_list_names_each_folder_with_its_parents_and_the_missing_ones_last() {
        let inv = inventory();
        let list = listed(&inv, &set(&[99, 12, 20]));
        assert_eq!(
            list,
            vec![
                Listed {
                    folder: id(20),
                    name: Some("Kira Outfit".into()),
                    path: vec!["Objects".into()],
                },
                Listed {
                    folder: id(12),
                    name: Some("Kitchen".into()),
                    path: vec!["Objects".into(), "Furniture".into(), "Chairs".into()],
                },
                Listed {
                    folder: id(99),
                    name: None,
                    path: Vec::new(),
                },
            ]
        );
    }
}
