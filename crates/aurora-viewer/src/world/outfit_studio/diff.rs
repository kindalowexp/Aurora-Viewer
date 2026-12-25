//! The change from what is worn to a state of the history: what comes off,
//! what goes on, what stays. Going back turns it into one
//! `appearance::Action::Force`, so the Current Outfit is written once, with
//! RLVa's locks and the layer order handled by the ordinary wear.

use super::{DraftItem, ItemInfo};
use crate::world::appearance::WearRequest;
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub take_off: Vec<Uuid>,
    pub put_on: Vec<DraftItem>,
    pub keep: Vec<Uuid>,
    /// Worn items the staged outfit leaves out that cannot come off (the
    /// viewer's bridge, an RLVa lock): they stay.
    pub pinned: Vec<Uuid>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.take_off.is_empty() && self.put_on.is_empty()
    }
}

/// `worn` are the original items worn now, in Current Outfit order;
/// `pinned` those that never come off. Body parts the staged outfit lacks
/// stay on: an avatar always wears one of each, and taking the last one off
/// is refused by the wear (LLAgentWearables::removeWearable).
pub fn diff(worn: &[Uuid], staged: &[DraftItem], info: impl Fn(Uuid) -> Option<ItemInfo>, pinned: &HashSet<Uuid>) -> Diff {
    let staged_ids: HashSet<Uuid> = staged.iter().map(|s| s.item).collect();
    let staged_bodyparts: HashSet<u8> = staged
        .iter()
        .filter_map(|s| info(s.item))
        .filter(ItemInfo::is_bodypart)
        .map(|it| it.flags_type)
        .collect();
    let worn_ids: HashSet<Uuid> = worn.iter().copied().collect();
    let mut out = Diff::default();
    for id in worn {
        if staged_ids.contains(id) {
            out.keep.push(*id);
        } else if pinned.contains(id) {
            out.pinned.push(*id);
        } else if info(*id).is_some_and(|it| it.is_bodypart() && !staged_bodyparts.contains(&it.flags_type)) {
            out.keep.push(*id);
        } else {
            out.take_off.push(*id);
        }
    }
    let mut seen = HashSet::new();
    for entry in staged {
        if !worn_ids.contains(&entry.item) && seen.insert(entry.item) && info(entry.item).is_some() {
            out.put_on.push(entry.clone());
        }
    }
    out
}

/// The wears of `Action::Force` for the items going on: an attachment is
/// added on the point it was worn on, beside what holds it; clothing adds a
/// layer; a body part replaces its type whatever the flag says.
pub fn wear_requests(diff: &Diff) -> Vec<WearRequest> {
    diff.put_on
        .iter()
        .map(|e| WearRequest {
            item: e.item,
            replace: false,
            point: e.point,
        })
        .collect()
}
