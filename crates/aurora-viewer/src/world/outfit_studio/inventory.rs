//! What the Studio reads from the inventory and hands to the outfit
//! pipeline: an item's kind and saved point, a saved look's items, the worn
//! outfit in Current Outfit order, and the `appearance::Action::Force` that
//! wears a change in one Current Outfit update.

use super::diff::{Diff, wear_requests};
use super::follow::Moving;
use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, DraftItem, HistoryEntry, ItemInfo, WornItem};
use crate::world::appearance::{self, Action, WearRequest};
use crate::world::inventory::{Inventory, actions};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const AT_LINK: i32 = 24;

/// The original an inventory entry stands for: itself, or a link's target.
pub fn original(inv: &Inventory, id: Uuid) -> Option<Uuid> {
    let it = inv.items.get(&id)?;
    if it.asset_type == AT_LINK {
        inv.items.contains_key(&it.asset_id).then_some(it.asset_id)
    } else {
        Some(id)
    }
}

/// An item the avatar can wear, as the Studio sees it; `None` for anything
/// else, a link included (resolve it with `original` first).
pub fn item_info(inv: &Inventory, id: Uuid) -> Option<ItemInfo> {
    let it = inv.items.get(&id)?;
    if !matches!(it.asset_type, AT_CLOTHING | AT_OBJECT | AT_BODYPART) {
        return None;
    }
    Some(ItemInfo {
        id,
        name: it.name.clone(),
        asset_type: it.asset_type,
        flags_type: (it.flags & 0xff) as u8,
        copy: actions::held(inv, it) & actions::COPY != 0,
        // (a version of the user's is what its product is)
        folders: user_folders(inv, super::my_versions::version_home(inv, it)),
    })
}

/// The names of `folder` and of its parent that are the user's own folders
/// (no system folder, no saved look), the nearest first.
fn user_folders(inv: &Inventory, folder: Uuid) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = folder;
    for _ in 0..2 {
        let Some(f) = inv.folders.get(&at) else {
            break;
        };
        if f.info.type_default == -1 {
            out.push(f.info.name.clone());
        }
        at = f.info.parent;
    }
    out
}

/// The wearable originals of a saved look, in the folder's order; the
/// viewer's bridge left out, as `appearance::is_bridge` leaves it out of
/// every outfit.
pub fn outfit_contents(inv: &Inventory, folder: Uuid) -> Vec<Uuid> {
    let mut out = Vec::new();
    for link in appearance::folder_links(inv, folder) {
        if !link.folder && !appearance::is_bridge(inv, link.target) && item_info(inv, link.target).is_some() && !out.contains(&link.target)
        {
            out.push(link.target);
        }
    }
    out
}

/// The worn outfit: the originals linked in the Current Outfit, in its
/// order, each attachment at the point it is worn on now; clothing keeps its
/// place in its wearable type.
pub fn worn(inv: &Inventory, points: &HashMap<Uuid, u8>) -> Vec<WornItem> {
    let Some(cof) = appearance::cof(inv) else {
        return Vec::new();
    };
    let mut layers: HashMap<u8, u8> = HashMap::new();
    appearance::folder_links(inv, cof)
        .into_iter()
        .filter(|l| !l.folder)
        .filter_map(|l| item_info(inv, l.target))
        .map(|it| {
            let layer = if it.is_clothing() {
                let next = layers.entry(it.flags_type).or_default();
                let layer = *next;
                *next = next.saturating_add(1);
                layer
            } else {
                0
            };
            WornItem {
                item: it.id,
                point: points.get(&it.id).copied().unwrap_or(0),
                layer,
            }
        })
        .collect()
}

/// The outfit as the Studio shows and changes it: `worn`, then the objects
/// on the avatar (`points`) that the Current Outfit does not link yet, then
/// those still on their way, without those just taken off (`moving`,
/// `follow::Arrivals`). The viewer links an object only some seconds after
/// it arrived (`World::update_attachment_inventory`): read from the links
/// alone, a piece just put on would not show, and the next one would not
/// take it off.
pub fn wearing(inv: &Inventory, points: &HashMap<Uuid, u8>, moving: &Moving) -> Vec<WornItem> {
    let mut out = worn(inv, points);
    let mut arrived: Vec<(Uuid, u8)> = points
        .iter()
        .filter(|(_, point)| **point != 0)
        .map(|(id, point)| (*id, *point))
        .collect();
    // a map has no order of its own: the same outfit always reads the same
    arrived.sort_unstable();
    for (item, point) in arrived.into_iter().chain(moving.coming.iter().copied()) {
        if !out.iter().any(|w| w.item == item) && item_info(inv, item).is_some() {
            out.push(WornItem { item, point, layer: 0 });
        }
    }
    out.retain(|w| !moving.going.contains(&w.item));
    out
}

/// The items that never come off with a Studio change: the viewer's bridge.
/// RLVa's locks are kept by the wear itself (`World::rlva_prepare_attachments`).
pub fn pinned(inv: &Inventory, worn: &[WornItem]) -> HashSet<Uuid> {
    worn.iter().map(|w| w.item).filter(|id| appearance::is_bridge(inv, *id)).collect()
}

/// A worn state to go back to.
pub fn snapshot(worn: &[WornItem], label: &str, at: i64) -> HistoryEntry {
    HistoryEntry {
        at,
        label: super::clip_name(label),
        items: worn.to_vec(),
    }
}

/// The staged list a history state wears again: clothing in its layer
/// order, attachments on the points they were worn on, replacing nothing.
pub fn staged_from_history(entry: &HistoryEntry) -> Vec<DraftItem> {
    let mut items = entry.items.clone();
    items.sort_by_key(|w| w.layer);
    items
        .into_iter()
        .map(|w| DraftItem {
            item: w.item,
            point: w.point,
        })
        .collect()
}

/// The one outfit update that wears `diff`; `None` when nothing changes.
pub fn force_action(diff: &Diff) -> Option<Action> {
    (!diff.is_empty()).then(|| Action::Force {
        remove: diff.take_off.clone(),
        wear: wear_requests(diff),
    })
}

/// The update that wears a change of the board: each item on its own
/// point, beside what is there (the change took off what it replaces).
pub fn board_action(change: &super::board::Change) -> Option<Action> {
    change.changes_outfit().then(|| Action::Force {
        remove: change.remove.clone(),
        wear: change
            .wear
            .iter()
            .map(|item| WearRequest {
                item: *item,
                replace: false,
                point: 0,
            })
            .collect(),
    })
}
