//! What each item is on its product card (a version, an extra, a HUD), and
//! which versions are made for the worn body, read ahead (Aurora's own).
//!
//! The wardrobe asks both for every card at each letter of a search. Found
//! by going through the card's lists they took longer than a frame with a
//! big wardrobe, so the `reading` finds them on its thread (`Cards`), and
//! the wardrobe looks them up.

use super::variants::{self, Body, Group, Groups, RowKind};
use super::{Data, ItemInfo, inventory as studio_inv};
use crate::world::inventory::Inventory;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// What an item is on its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A version of the main piece (`Group::members`, by index).
    Version(usize),
    /// A further copy of this version (the product unpacked twice). A copy
    /// of anything else is what the first one is.
    Copy(Uuid),
    /// The other side of a pair whose first side is this member.
    Together(Uuid),
    /// A piece of the user's own copy in a subfolder (`Group::variations`).
    Variation(usize),
    /// A version of an extra (`Group::extras`, by index).
    Extra(usize),
    /// A HUD of an extra, worn only with it.
    ExtraHud(usize),
    Hud,
    Alpha,
}

/// Where an item shows in the wardrobe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// On the product's card.
    Card,
    /// On the card of its own an extra also has (`Extra::alone`: a hat, a
    /// crown), where a click wears only it.
    Alone(usize),
    /// A HUD or an alpha: the product's card stands for it; it shows alone
    /// only where its place is filtered.
    Piece,
}

pub fn role(group: &Group, id: Uuid) -> Option<Role> {
    if let Some(at) = group.members.iter().position(|m| *m == id) {
        return Some(Role::Version(at));
    }
    let kept = group.copies.iter().find(|(_, copies)| copies.contains(&id)).map(|(kept, _)| *kept);
    if let Some(kept) = kept.filter(|kept| *kept != id) {
        return Some(part(group, kept).unwrap_or(Role::Copy(kept)));
    }
    part(group, id)
}

/// What an item is that is neither a version nor a copy.
fn part(group: &Group, id: Uuid) -> Option<Role> {
    if let Some((member, _)) = group.together.iter().find(|(_, with)| with.contains(&id)) {
        return Some(Role::Together(*member));
    }
    if let Some(at) = group.extras.iter().position(|e| e.members.contains(&id)) {
        return Some(Role::Extra(at));
    }
    if let Some(at) = group.extras.iter().position(|e| e.huds.contains(&id)) {
        return Some(Role::ExtraHud(at));
    }
    if group.huds.contains(&id) {
        return Some(Role::Hud);
    }
    if group.alphas.contains(&id) || group.extras.iter().any(|e| e.drawn.iter().any(|drawn| drawn.item == id)) {
        return Some(Role::Alpha);
    }
    group.variations.iter().position(|v| v.items.contains(&id)).map(Role::Variation)
}

pub fn slot(group: &Group, role: Role) -> Slot {
    match role {
        Role::Version(_) | Role::Copy(_) | Role::Together(_) | Role::Variation(_) => Slot::Card,
        Role::Extra(at) if group.extras.get(at).is_some_and(|e| e.alone) => Slot::Alone(at),
        Role::Extra(_) => Slot::Card,
        Role::ExtraHud(_) | Role::Hud | Role::Alpha => Slot::Piece,
    }
}

/// The versions made for the body `body`: the one "Fits my body" reads as
/// made for it, else those of the Body row's values `start` picks (the
/// shape of the body: "Legacy Perky" before "Legacy").
pub fn body_versions(inv: &Inventory, data: &Data, group: &Group, body: &Body) -> Vec<Uuid> {
    let infos = || -> Vec<ItemInfo> { group.members.iter().filter_map(|id| studio_inv::item_info(inv, *id)).collect() };
    if let Some(brand) = body.brand
        && let Some(fits) = variants::pick(&infos(), brand)
    {
        return vec![fits];
    }
    let rows: Vec<usize> = group
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.kind == RowKind::Body)
        .map(|(r, _)| r)
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let begun = variants::start(inv, data, group, body);
    group
        .members
        .iter()
        .zip(&group.picks)
        .filter(|(_, own)| {
            rows.iter().all(|r| {
                begun
                    .choice
                    .picks
                    .get(*r)
                    .copied()
                    .flatten()
                    .is_some_and(|want| own.get(*r) == Some(&want))
            })
        })
        .map(|(m, _)| *m)
        .collect()
}

/// Both for every card of a reading.
#[derive(Debug, Default)]
pub struct Cards {
    roles: HashMap<Uuid, Role>,
    /// The body the versions were found for, and the data they were found
    /// with.
    body: Body,
    data: Arc<Data>,
    /// The versions made for it, by the card's number (`Groups::card`).
    made: Vec<Vec<Uuid>>,
}

impl Cards {
    pub fn read(inv: &Inventory, data: &Arc<Data>, groups: &Groups, body: Body) -> Self {
        let made = groups.all().iter().map(|group| match group.members[..] {
            [] | [_] => Vec::new(),
            _ => body_versions(inv, data, group, &body),
        });
        Self {
            made: made.collect(),
            roles: groups.on_cards().filter_map(|(id, group)| Some((id, role(group, id)?))).collect(),
            body,
            data: Arc::clone(data),
        }
    }

    /// What `id` is on the card it goes with (`Groups::card_of`).
    pub fn role(&self, id: Uuid) -> Option<Role> {
        self.roles.get(&id).copied()
    }

    /// `body_versions` of every card with several versions, by the card's
    /// number; `None` when they were found for another body, or before the
    /// user changed what a card starts with (`variants::start`).
    pub fn made_for(&self, data: &Data, body: &Body) -> Option<&[Vec<Uuid>]> {
        let was = &*self.data;
        let same = std::ptr::eq(was, data)
            || (was.view.ask_variant == data.view.ask_variant
                && was.variant_folders == data.variant_folders
                && was.store_bodies == data.store_bodies);
        (same && self.body == *body).then_some(&self.made)
    }
}
