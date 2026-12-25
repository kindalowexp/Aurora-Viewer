//! The copy of the folders and items a reading of the Studio works on
//! (`reading`), kept from one reading to the next. Copying a big inventory
//! takes longer than a frame, and each piece put on or taken off asks for
//! a new reading: only the items written since the last one
//! (`Items::changed_since`) and the folders that differ are copied again.
//! The first copy is of everything: a few threads copy the items while the
//! frame waits, and the reading's own thread puts them in their table
//! (`Mirror::inventory`), which takes longer than copying them.
//! Aurora's own.

use crate::world::inventory::Inventory;
use aurora_net::inventory::InvItem;
use uuid::Uuid;

/// How many threads copy a whole inventory, and from how many items on.
const COPIERS: usize = 6;
const MANY: usize = 4000;

/// The copy, empty before the first reading.
#[derive(Default)]
pub struct Mirror {
    copy: Inventory,
    /// Every item, copied and not yet in the copy's table.
    whole: Option<Vec<InvItem>>,
    /// The number of the first write of the items the copy does not have;
    /// none before the first copy.
    next: Option<u64>,
}

impl Mirror {
    /// The folders and items as they were at the last `follow`.
    pub fn inventory(&mut self) -> &Inventory {
        if let Some(whole) = self.whole.take() {
            self.copy.items = whole.into_iter().map(|item| (item.id, item)).collect();
        }
        &self.copy
    }

    /// Brings the copy up to `inv`.
    pub fn follow(&mut self, inv: &Inventory) {
        if self.whole.is_some() {
            // the last copy was never read
            self.next = None;
        }
        let written: Option<Vec<Uuid>> = self.next.and_then(|next| inv.items.changed_since(next)).map(Iterator::collect);
        match written {
            Some(written) => {
                for id in written {
                    match inv.items.get(&id) {
                        Some(item) if self.copy.items.get(&id) == Some(item) => {}
                        Some(item) => {
                            self.copy.items.insert(id, item.clone());
                        }
                        None => {
                            self.copy.items.remove(&id);
                        }
                    }
                }
                // a write the journal missed
                if self.copy.items.len() != inv.items.len() {
                    self.whole = Some(every_item(inv));
                }
            }
            None => self.whole = Some(every_item(inv)),
        }
        self.next = Some(inv.items.revision());
        self.copy.folders.retain(|id, _| inv.folders.contains_key(id));
        for (id, folder) in &inv.folders {
            if self.copy.folders.get(id) != Some(folder) {
                self.copy.folders.insert(*id, folder.clone());
            }
        }
        self.copy.owner = inv.owner;
        self.copy.root = inv.root;
        self.copy.lib_root = inv.lib_root;
        self.copy.lib_owner = inv.lib_owner;
        self.copy.generation = inv.generation;
        // what it looked up in the folders as they were
        self.copy.system_folders = Default::default();
    }
}

/// A copy of every item, made by a few threads when there are many. The
/// threads are its own: those of the shared pool may be busy with pictures,
/// and the frame waits for these.
fn every_item(inv: &Inventory) -> Vec<InvItem> {
    let items: Vec<&InvItem> = inv.items.values().collect();
    let copy = |part: &[&InvItem]| part.iter().map(|item| (*item).clone()).collect::<Vec<InvItem>>();
    if items.len() < MANY {
        return copy(&items);
    }
    let parts: Vec<Vec<InvItem>> = std::thread::scope(|scope| {
        let threads: Vec<_> = items
            .chunks(items.len().div_ceil(COPIERS))
            .map(|part| (part, std::thread::Builder::new().spawn_scoped(scope, move || copy(part))))
            .collect();
        let made = threads.into_iter().map(|(part, thread)| {
            let made = thread.ok().and_then(|t| t.join().ok());
            made.unwrap_or_else(|| copy(part))
        });
        made.collect()
    });
    parts.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, name: &str, kind: i32) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: inv.root,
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
        inv.generation += 1;
    }

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                ..Default::default()
            },
        );
        if let Some(folder) = inv.folders.get_mut(&id(parent)) {
            folder.items.push(id(n));
        }
        inv.generation += 1;
    }

    fn inventory() -> Inventory {
        let mut inv = Inventory {
            root: id(1),
            owner: id(9),
            ..Default::default()
        };
        folder(&mut inv, 1, "My Inventory", 8);
        folder(&mut inv, 10, "Boots", -1);
        folder(&mut inv, 20, "Rings", -1);
        item(&mut inv, 11, 10, "Left Boot");
        item(&mut inv, 12, 10, "Right Boot");
        item(&mut inv, 21, 20, "Ring");
        inv
    }

    fn same(mirror: &mut Mirror, inv: &Inventory) {
        let copy = mirror.inventory();
        assert_eq!(*copy.items, *inv.items);
        assert_eq!(copy.folders, inv.folders);
        assert_eq!((copy.root, copy.owner, copy.generation), (inv.root, inv.owner, inv.generation));
    }

    #[test]
    fn it_follows_every_kind_of_change() {
        let mut inv = inventory();
        let mut mirror = Mirror::default();
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        // added, renamed, moved, removed
        item(&mut inv, 13, 10, "Spare Boot");
        if let Some(it) = inv.items.get_mut(&id(11)) {
            it.name = "Left Boot, red".into();
        }
        if let Some(it) = inv.items.get_mut(&id(12)) {
            it.parent = id(20);
        }
        inv.items.remove(&id(21));
        inv.generation += 1;
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        // folders: one new, one renamed, one gone
        folder(&mut inv, 30, "Hats", -1);
        if let Some(f) = inv.folders.get_mut(&id(10)) {
            f.info.name = "Shoes".into();
        }
        inv.folders.remove(&id(20));
        inv.generation += 1;
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        // many at once
        for n in 0..10_000 {
            item(&mut inv, 1_000 + n, 30, "Hat");
        }
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        for it in inv.items.values_mut() {
            it.name.push('!');
        }
        inv.items.retain(|id, _| id.as_u128() % 2 == 0);
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        // another account's
        mirror.follow(&inventory());
        same(&mut mirror, &inventory());
    }

    #[test]
    fn nothing_written_copies_nothing() {
        let mut inv = inventory();
        let mut mirror = Mirror::default();
        mirror.follow(&inv);
        let at = |mirror: &mut Mirror| mirror.inventory().items[&id(11)].name.as_ptr();
        let before = at(&mut mirror);
        // lent out, and given back as it was
        inv.items.get_mut(&id(11)).expect("the boot");
        item(&mut inv, 13, 10, "Spare Boot");
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        assert_eq!(before, at(&mut mirror), "the record it had");
    }

    #[test]
    fn a_copy_never_read_is_made_again() {
        let mut inv = inventory();
        for n in 0..MANY as u128 + 7 {
            item(&mut inv, 1_000 + n, 10, "Boot");
        }
        let mut mirror = Mirror::default();
        mirror.follow(&inv);
        assert_eq!(mirror.whole.as_ref().map(Vec::len), Some(inv.items.len()));
        inv.items.remove(&id(1_000));
        item(&mut inv, 9, 20, "Ring");
        mirror.follow(&inv);
        same(&mut mirror, &inv);
        assert!(mirror.whole.is_none());
    }

    #[test]
    fn it_finds_a_system_folder_made_since() {
        let mut inv = inventory();
        let mut mirror = Mirror::default();
        mirror.follow(&inv);
        assert_eq!(mirror.inventory().system_folder(14), None);
        folder(&mut inv, 40, "Trash", 14);
        // the same generation, as a change within one frame may leave it
        inv.generation -= 1;
        mirror.follow(&inv);
        assert_eq!(mirror.inventory().system_folder(14), Some(id(40)));
    }
}
