//! The alphas the user drew for a card (Outfit Studio, Aurora's own;
//! `alpha_paint`): the layer is an ordinary item of the inventory, and the
//! Studio's file keeps which card it was drawn for (`Data::drawn_alphas`),
//! by the card's pieces. The card then puts it on by itself, before an
//! alpha that came with the product (`beside::alphas_for`), and it comes
//! off with the card (`along`).
//!
//! It counts for every colour of the card. A card with versions for several
//! bodies uses it on the body it was drawn on only: another body's version
//! covers other skin. One drawn for an extra with a card of its own (the
//! boots of a dress) goes with that extra, on its own card and on the
//! product's (`Extra::drawn`).

use super::variants::{Body, Group, Row, RowKind, items_of};
use super::{AT_CLOTHING, Data, dedup_by_id};
use crate::world::inventory::{Inventory, actions};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// The folder type of the Trash.
const TRASH: i32 = 14;
/// The drawn alphas kept in the file, the oldest forgotten first.
const MAX: usize = 2000;
/// The pieces of a card kept for one.
const MAX_PIECES: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawnAlpha {
    /// The alpha layer.
    pub item: Uuid,
    /// The card it is for, by its versions as they were then.
    pub pieces: Vec<Uuid>,
    /// The body worn while it was drawn (`body_name`); empty: not known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// Drawn to go on with the product's own alphas, not instead of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beside: bool,
    /// The alphas drawn before that it goes on with, not instead of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over: Vec<Uuid>,
}

/// The worn body as a drawn alpha remembers it: its brand.
pub fn body_name(body: &Body) -> String {
    body.brand.map(|brand| brand.name().to_owned()).unwrap_or_default()
}

impl Data {
    /// Keeps which card an alpha layer was drawn for; `kept`: the card's
    /// alphas that were on and stay on with it.
    pub fn link_alpha(&mut self, mut drawn: DrawnAlpha, kept: &[Uuid]) {
        let (over, shop): (Vec<Uuid>, Vec<Uuid>) = kept.iter().partition(|id| self.drawn_alphas.iter().any(|known| known.item == **id));
        drawn.over = over;
        drawn.beside = !shop.is_empty();
        self.drawn_alphas.retain(|known| known.item != drawn.item);
        self.drawn_alphas.push(drawn);
        self.sanitize_drawn_alphas();
    }

    pub(super) fn sanitize_drawn_alphas(&mut self) {
        for drawn in &mut self.drawn_alphas {
            drawn.pieces.retain(|id| !id.is_nil());
            dedup_by_id(&mut drawn.pieces, |id| *id);
            drawn.pieces.truncate(MAX_PIECES);
            let item = drawn.item;
            drawn.over.retain(|id| !id.is_nil() && *id != item);
            dedup_by_id(&mut drawn.over, |id| *id);
            drawn.over.truncate(MAX_PIECES);
        }
        self.drawn_alphas.retain(|drawn| !drawn.item.is_nil() && !drawn.pieces.is_empty());
        dedup_by_id(&mut self.drawn_alphas, |drawn| drawn.item);
        let excess = self.drawn_alphas.len().saturating_sub(MAX);
        self.drawn_alphas.drain(..excess);
    }
}

/// The drawn alphas whose card is still there, with a piece of it: their
/// names say nothing about where they go (`variants::find`). What lies in
/// the Trash cannot be worn: it would keep its card off with it.
pub(super) fn linked<'a>(inv: &Inventory, data: &'a Data) -> Vec<(&'a DrawnAlpha, Uuid)> {
    let there = |id: &Uuid| inv.items.contains_key(id) && !actions::in_type(inv, *id, TRASH);
    data.drawn_alphas
        .iter()
        .filter(|drawn| inv.items.get(&drawn.item).is_some_and(|it| it.asset_type == AT_CLOTHING) && there(&drawn.item))
        .filter_map(|drawn| Some((drawn, *drawn.pieces.iter().find(|id| there(id))?)))
        .collect()
}

/// Gives each card the alphas drawn for it; a piece alone gets a card for
/// it.
pub(super) fn join(inv: &Inventory, linked: &[(&DrawnAlpha, Uuid)], found: &mut Vec<Group>) {
    if linked.is_empty() {
        return;
    }
    let mut at: HashMap<Uuid, usize> = HashMap::new();
    // the extras that also have a card alone, by the cards they are on (one
    // hat for every colour of a hair) and their place there, and those cards
    let mut extras: HashMap<Uuid, Vec<(usize, usize)>> = HashMap::new();
    let mut alone_at: HashMap<Uuid, usize> = HashMap::new();
    // a product's own card before the one an extra of it also has alone
    for alone in [false, true] {
        for (i, group) in found.iter().enumerate().filter(|(_, group)| group.alone == alone) {
            for id in items_of(group) {
                at.entry(id).or_insert(i);
            }
            for (e, extra) in group.extras.iter().enumerate().filter(|(_, extra)| extra.alone) {
                for id in with_copies(group, &extra.members) {
                    extras.entry(*id).or_default().push((i, e));
                }
            }
            for id in with_copies(group, &group.members).filter(|_| alone) {
                alone_at.entry(*id).or_insert(i);
            }
        }
    }
    for (drawn, piece) in linked {
        if let Some(on) = drawn.pieces.iter().find_map(|id| extras.get(id)) {
            let mut alone = drawn.pieces.iter().find_map(|id| alone_at.get(id)).copied();
            for (card, e) in on {
                let Some(extra) = found.get_mut(*card).and_then(|group| group.extras.get_mut(*e)) else {
                    continue;
                };
                extra.drawn.push((*drawn).clone());
                alone = alone.or_else(|| extra.members.iter().find_map(|id| alone_at.get(id)).copied());
            }
            if let Some(group) = alone.and_then(|at| found.get_mut(at)) {
                give(group, drawn);
            }
            continue;
        }
        let card = drawn.pieces.iter().find_map(|id| at.get(id)).copied().unwrap_or_else(|| {
            found.push(Group {
                members: vec![*piece],
                folder: inv.items.get(piece).map(|it| it.parent),
                fits: vec![Vec::new()],
                ..Group::default()
            });
            at.insert(*piece, found.len() - 1);
            found.len() - 1
        });
        if let Some(group) = found.get_mut(card) {
            give(group, drawn);
        }
    }
}

/// `ids` and their copies on the card.
fn with_copies<'a>(group: &'a Group, ids: &'a [Uuid]) -> impl Iterator<Item = &'a Uuid> {
    let copies = group.copies.iter().filter(|(kept, _)| ids.contains(kept));
    ids.iter().chain(copies.flat_map(|(_, more)| more))
}

fn give(group: &mut Group, drawn: &DrawnAlpha) {
    group.alphas.push(drawn.item);
    group.alpha_purposes.push(Default::default());
    group.drawn.push(drawn.clone());
}

/// Of the alphas `drawn` for a card with `rows`, those that go on with it
/// on `body`, the newest and what it was drawn over, and whether the
/// product's own go on too; none when nothing was drawn for that body.
pub(super) fn worn_with(drawn: &[DrawnAlpha], rows: &[Row], body: &Body) -> Option<(Vec<Uuid>, bool)> {
    let worn = body_name(body);
    let bodies = rows.iter().any(|row| row.kind == RowKind::Body);
    let newest = drawn
        .iter()
        .rev()
        .find(|drawn| !bodies || drawn.body.is_empty() || worn.is_empty() || drawn.body == worn)?;
    let still = |id: &Uuid| drawn.iter().any(|known| known.item == *id);
    let mut out = vec![newest.item];
    out.extend(newest.over.iter().copied().filter(still));
    Some((out, newest.beside))
}

/// Whether the alpha was drawn for the card.
pub(super) fn is_drawn(group: &Group, id: Uuid) -> bool {
    group.drawn.iter().any(|drawn| drawn.item == id)
}

/// The drawn alphas' items of `linked`.
pub(super) fn items(linked: &[(&DrawnAlpha, Uuid)]) -> HashSet<Uuid> {
    linked.iter().map(|(drawn, _)| drawn.item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use crate::world::outfit_studio::fit::Brand;
    use crate::world::outfit_studio::store::Store;
    use crate::world::outfit_studio::variants::{Choice, Groups, wear_items};
    use crate::world::outfit_studio::{AT_OBJECT, wt};
    use aurora_net::inventory::{InvFolder, InvItem};
    use std::sync::Arc;

    const LEGACY: u128 = 20;
    const REBORN: u128 = 21;
    const SHOP_ALPHA: u128 = 22;
    const HAT: u128 = 23;
    const DRAWN: u128 = 24;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// A dress for two bodies with its alpha, a hat alone, and an alpha the
    /// user drew, whose name says nothing.
    fn inventory() -> Inventory {
        let mut inv = Inventory::default();
        for (n, parent, kind, name) in [
            (1, 0, 8, "My Inventory"),
            (2, 1, 5, "Clothing"),
            (3, 2, -1, "Vela Dress"),
            (4, 2, -1, "Hats"),
        ] {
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
            if let Some(folder) = inv.folders.get_mut(&id(parent)) {
                folder.children.push(id(n));
            }
        }
        inv.root = id(1);
        let layer = (AT_CLOTHING, u32::from(wt::ALPHA));
        for (n, parent, name, (asset_type, flags)) in [
            (LEGACY, 3, "Vela Dress - Legacy", (AT_OBJECT, 1)),
            (REBORN, 3, "Vela Dress - Reborn", (AT_OBJECT, 1)),
            (SHOP_ALPHA, 3, "Vela Dress - Alpha", layer),
            (HAT, 4, "Odell Straw Hat", (AT_OBJECT, 2)),
            (DRAWN, 3, "mine", layer),
        ] {
            inv.items.insert(
                id(n),
                InvItem {
                    id: id(n),
                    parent: id(parent),
                    name: name.into(),
                    asset_type,
                    flags,
                    creator: id(900),
                    ..Default::default()
                },
            );
            if let Some(folder) = inv.folders.get_mut(&id(parent)) {
                folder.items.push(id(n));
            }
        }
        inv
    }

    fn cards(inv: &Inventory, drawn: Option<DrawnAlpha>) -> Arc<Groups> {
        let mut data = Data::default();
        if let Some(drawn) = drawn {
            data.drawn_alphas.push(drawn);
        }
        Store::in_memory(data).variants_now(inv)
    }

    fn drawn(pieces: &[u128], body: &str, beside: bool) -> Option<DrawnAlpha> {
        Some(DrawnAlpha {
            item: id(DRAWN),
            pieces: pieces.iter().map(|n| id(*n)).collect(),
            body: body.to_owned(),
            beside,
            over: Vec::new(),
        })
    }

    fn on(brand: Brand) -> Body {
        Body {
            brand: Some(brand),
            shapes: Vec::new(),
            heads: Vec::new(),
        }
    }

    /// The alphas that go on with the version of `member` on `body`.
    fn alphas(cards: &Groups, member: u128, body: &Body) -> Vec<Uuid> {
        let group = cards.card_of(id(member)).expect("a card");
        let at = group.members.iter().position(|m| *m == id(member));
        super::super::beside::alphas_for(group, at, body)
    }

    #[test]
    fn a_drawn_alpha_goes_on_instead_of_the_products() {
        let inv = inventory();
        let body = on(Brand::Legacy);
        assert_eq!(alphas(&cards(&inv, None), LEGACY, &body), [id(SHOP_ALPHA)]);
        let found = cards(&inv, drawn(&[LEGACY, REBORN], "", false));
        assert_eq!(alphas(&found, LEGACY, &body), [id(DRAWN)]);
        // offered on the card with the product's own
        let card = found.card_of(id(LEGACY)).expect("a card");
        assert!(card.alphas.contains(&id(DRAWN)) && card.alphas.contains(&id(SHOP_ALPHA)));
        assert_eq!(card.alphas.len(), card.alpha_purposes.len());

        let found = cards(&inv, drawn(&[LEGACY, REBORN], "", true));
        assert_eq!(alphas(&found, LEGACY, &body), [id(DRAWN), id(SHOP_ALPHA)], "drawn beside it");
    }

    #[test]
    fn a_drawn_alpha_is_for_the_body_it_was_drawn_on() {
        let inv = inventory();
        let body = on(Brand::Legacy);
        let found = cards(&inv, drawn(&[LEGACY, REBORN], &body_name(&body), false));
        assert_eq!(alphas(&found, LEGACY, &body), [id(DRAWN)]);
        assert_eq!(alphas(&found, REBORN, &on(Brand::Reborn)), [id(SHOP_ALPHA)]);
    }

    #[test]
    fn a_piece_without_a_card_gets_one_for_its_alpha() {
        let inv = inventory();
        assert!(cards(&inv, None).card_of(id(HAT)).is_none());
        let found = cards(&inv, drawn(&[HAT], "", false));
        let card = found.card_of(id(HAT)).expect("a card");
        assert_eq!(wear_items(card, &Choice::default(), &Body::default()), [id(HAT), id(DRAWN)]);
        assert_eq!(
            alphas(&found, LEGACY, &on(Brand::Legacy)),
            [id(SHOP_ALPHA)],
            "the dress keeps its own"
        );
    }

    #[test]
    fn a_link_whose_card_or_alpha_is_gone_changes_nothing() {
        let mut inv = inventory();
        let found = cards(&inv, drawn(&[999], "", false));
        assert_eq!(alphas(&found, LEGACY, &on(Brand::Legacy)), [id(SHOP_ALPHA)]);
        inv.items.remove(&id(DRAWN));
        let found = cards(&inv, drawn(&[LEGACY], "", false));
        assert_eq!(alphas(&found, LEGACY, &on(Brand::Legacy)), [id(SHOP_ALPHA)]);
    }

    #[test]
    fn one_in_the_trash_does_not_keep_the_card_off() {
        let mut inv = inventory();
        inv.folders.insert(
            id(5),
            Folder {
                info: InvFolder {
                    id: id(5),
                    parent: id(1),
                    name: "Trash".into(),
                    type_default: TRASH,
                    ..Default::default()
                },
                children: Vec::new(),
                items: vec![id(DRAWN)],
                state: FetchState::Fetched,
                library: false,
            },
        );
        inv.folders.get_mut(&id(1)).unwrap().children.push(id(5));
        inv.folders.get_mut(&id(3)).unwrap().items.retain(|item| *item != id(DRAWN));
        inv.items.get_mut(&id(DRAWN)).unwrap().parent = id(5);
        let found = cards(&inv, drawn(&[LEGACY, REBORN], "", false));
        assert_eq!(alphas(&found, LEGACY, &on(Brand::Legacy)), [id(SHOP_ALPHA)]);
        assert!(!items_of(found.card_of(id(LEGACY)).unwrap()).contains(&id(DRAWN)));
    }

    #[test]
    fn one_drawn_over_another_goes_on_with_it() {
        const SECOND: u128 = 25;
        let mut inv = inventory();
        let second = InvItem {
            id: id(SECOND),
            name: "mine too".into(),
            ..inv.items[&id(DRAWN)].clone()
        };
        inv.items.insert(id(SECOND), second);
        inv.folders.get_mut(&id(3)).unwrap().items.push(id(SECOND));
        let body = on(Brand::Legacy);
        let both = |kept: &[u128], again: &[u128]| {
            let kept: Vec<Uuid> = kept.iter().map(|n| id(*n)).collect();
            let again: Vec<Uuid> = again.iter().map(|n| id(*n)).collect();
            let mut data = Data::default();
            data.link_alpha(drawn(&[LEGACY, REBORN], "", false).unwrap(), &kept);
            let second = DrawnAlpha {
                item: id(SECOND),
                ..drawn(&[LEGACY, REBORN], "", false).unwrap()
            };
            data.link_alpha(second, &again);
            alphas(&Store::in_memory(data).variants_now(&inv), LEGACY, &body)
        };
        assert_eq!(both(&[], &[]), [id(SECOND)], "instead of the first");
        assert_eq!(both(&[], &[DRAWN]), [id(SECOND), id(DRAWN)]);
        assert_eq!(both(&[], &[SHOP_ALPHA]), [id(SECOND), id(SHOP_ALPHA)]);
        assert_eq!(both(&[SHOP_ALPHA], &[DRAWN, SHOP_ALPHA]), [id(SECOND), id(DRAWN), id(SHOP_ALPHA)]);
    }

    #[test]
    fn one_drawn_for_an_extra_goes_with_the_extra() {
        let hat = |drawn: Vec<DrawnAlpha>| super::super::variants::Extra {
            label: "Hat".into(),
            alone: true,
            members: vec![id(HAT)],
            drawn,
            ..Default::default()
        };
        let product = || Group {
            members: vec![id(LEGACY)],
            extras: vec![hat(Vec::new())],
            ..Group::default()
        };
        let own = Group {
            members: vec![id(HAT)],
            alone: true,
            ..Group::default()
        };
        let inv = inventory();
        let mine = drawn(&[HAT], "", false).unwrap();
        let mut found = vec![product(), own];
        join(&inv, &[(&mine, id(HAT))], &mut found);
        assert!(found[0].alphas.is_empty() && found[0].drawn.is_empty(), "not the dress's");
        assert_eq!(found[0].extras, [hat(vec![mine.clone()])]);
        assert_eq!((&found[1].alphas, &found[1].drawn), (&vec![id(DRAWN)], &vec![mine.clone()]));
        // the hat unpacked again, on two cards: the older copy is known
        let mut again = vec![product(), product()];
        for group in &mut again {
            group.extras[0].members = vec![id(30)];
            group.copies = vec![(id(30), vec![id(HAT)])];
        }
        join(&inv, &[(&mine, id(HAT))], &mut again);
        assert!(
            again
                .iter()
                .all(|group| group.alphas.is_empty() && group.extras[0].drawn == [mine.clone()])
        );
        assert_eq!(again.len(), 2);
        // on and off with the hat
        let dress = &found[0];
        let with_hat = Choice {
            extras: vec![Some(Vec::new())],
            ..Choice::default()
        };
        assert_eq!(wear_items(dress, &with_hat, &Body::default()), [id(LEGACY), id(HAT), id(DRAWN)]);
        let without = Choice {
            extras: vec![None],
            ..Choice::default()
        };
        assert_eq!(wear_items(dress, &without, &Body::default()), [id(LEGACY)]);
        let worn: HashSet<Uuid> = [LEGACY, HAT, DRAWN].into_iter().map(id).collect();
        let off = super::super::along::take_off_list(&found, dress, id(HAT), &worn);
        assert_eq!(off, [id(HAT), id(DRAWN)]);
    }

    #[test]
    fn the_file_keeps_one_link_an_alpha() {
        let mut data = Data::default();
        assert!(!serde_json::to_string(&data).unwrap().contains("drawn_alphas"));
        for pieces in [vec![], vec![LEGACY, LEGACY, REBORN], vec![HAT]] {
            data.link_alpha(drawn(&pieces, "", false).unwrap(), &[]);
        }
        assert_eq!(data.drawn_alphas, [drawn(&[HAT], "", false).unwrap()]);
        let text = serde_json::to_string(&data).unwrap();
        assert!(!text.contains("\"beside\"") && !text.contains("\"over\""), "{text}");
        let read: Data = serde_json::from_str(&text).unwrap();
        assert_eq!(read.drawn_alphas, data.drawn_alphas);
    }
}
