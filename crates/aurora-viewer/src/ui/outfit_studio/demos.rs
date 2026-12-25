//! The makers' demos among the wardrobe's cards (Outfit Studio, Aurora's
//! own): a small DEMO badge on a card that is only a demo
//! (`cards::badges`), and "Hide demos" in the settings menu, which leaves
//! those cards out of the wardrobe (`leave_out`). What a demo is, the item's
//! whole name says (`model::pieces::demo`). A product's card with versions
//! is a demo only when all of them are: one bought beside its demo is the
//! user's own piece. A demo worn still shows on the look.
//!
//! The name is read once per item, not every frame: what was found is kept
//! until the inventory or its cards change (`KNOWN`).

use super::product::{self, Slot};
use super::*;
use crate::world::outfit_studio::variants::{Group, Groups};
use std::cell::RefCell;

/// The badge's compact form and the settings row: a sample to try.
pub(super) const ICON: &str = "flask-filled";

/// Which cards are demos, as found for one inventory generation and one
/// finding of its cards.
#[derive(Default)]
struct Known {
    generation: u64,
    /// None while every version has a card of its own.
    cards: Option<Arc<Groups>>,
    items: HashMap<Uuid, bool>,
}

impl Known {
    fn holds_for(&self, generation: u64, cards: Option<&Arc<Groups>>) -> bool {
        self.generation == generation
            && match (&self.cards, cards) {
                (Some(old), Some(new)) => Arc::ptr_eq(old, new),
                (None, None) => true,
                _ => false,
            }
    }
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::new(Known::default());
}

/// Whether the card that shows `id` is a demo.
pub(super) fn is_demo(view: &View, id: Uuid) -> bool {
    let inv = view.inv();
    let cards = (!view.data.view.separate_variants).then(|| view.world.outfit_studio.variants(inv));
    KNOWN.with_borrow_mut(|known| {
        if !known.holds_for(inv.generation, cards.as_ref()) {
            *known = Known {
                generation: inv.generation,
                cards,
                items: HashMap::new(),
            };
        }
        if let Some(demo) = known.items.get(&id) {
            return *demo;
        }
        let group = known.cards.as_ref().and_then(|cards| cards.card_of(id));
        let named = |id: Uuid| inv.items.get(&id).is_some_and(|it| model::pieces::demo(&it.name));
        let demo = all_demos(group, id, named);
        known.items.insert(id, demo);
        demo
    })
}

/// Whether all the card of `id` stands for is a demo, as `named` reads an
/// item's name: every version, copy and variation of the main piece on a
/// product's card (its extras and HUDs seldom repeat the word), every
/// version of the extra on the extra's own card, else the item itself.
fn all_demos(group: Option<&Group>, id: Uuid, named: impl Fn(Uuid) -> bool) -> bool {
    let slot = group.and_then(|group| Some((group, product::slot(group, product::role(group, id)?))));
    match slot {
        Some((group, Slot::Card)) if !group.members.is_empty() => product::main_pieces(group).all(|piece| named(*piece)),
        Some((group, Slot::Alone(at))) => group
            .extras
            .get(at)
            .is_some_and(|extra| !extra.members.is_empty() && extra.members.iter().all(|piece| named(*piece))),
        _ => named(id),
    }
}

/// The wardrobe's cards without the demos while "Hide demos" is on, for
/// `frame::wardrobe_list`.
pub(super) fn leave_out(view: &View, cards: Vec<Uuid>) -> Vec<Uuid> {
    if !view.data.view.hide_demos {
        return cards;
    }
    cards.into_iter().filter(|id| !is_demo(view, *id)).collect()
}

/// The settings menu's switch (`settings::menu`).
pub(super) fn settings(ui: &mut egui::Ui, p: &Palette, view: &View, _st: &mut State, out: &mut Out) {
    let mut hide = view.data.view.hide_demos;
    if menu::toggle_tip(
        ui,
        p,
        ICON,
        aurora_i18n::tr!("outfit-studio-hide-demos"),
        &mut hide,
        aurora_i18n::tr!("outfit-studio-hide-demos-tip"),
    ) {
        out.edits.push(Edit::HideDemos(hide));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::outfit_studio::variants::Extra;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    /// Items 100 and up are named demos.
    fn named(id: Uuid) -> bool {
        id.as_u128() >= 100
    }

    #[test]
    fn a_card_is_a_demo_only_when_all_its_versions_are() {
        assert!(all_demos(None, id(100), named), "an item alone");
        assert!(!all_demos(None, id(1), named));
        let bought = Group {
            members: ids(&[1, 100]),
            ..Default::default()
        };
        assert!(!all_demos(Some(&bought), id(1), named));
        assert!(!all_demos(Some(&bought), id(100), named), "the demo beside the bought one");
        let demo = Group {
            members: ids(&[100, 101]),
            huds: ids(&[7]),
            extras: vec![Extra {
                members: ids(&[8]),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(all_demos(Some(&demo), id(101), named), "its HUD and bangs need not say it");
        assert!(!all_demos(Some(&demo), id(7), named), "a HUD listed alone goes by its own name");
        let copied = Group {
            copies: vec![(id(100), ids(&[2]))],
            ..demo
        };
        assert!(!all_demos(Some(&copied), id(100), named), "a copy that is no demo");
    }

    #[test]
    fn an_extras_own_card_goes_by_the_extra() {
        let hair = Group {
            members: ids(&[100]),
            extras: vec![Extra {
                alone: true,
                members: ids(&[1]),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(all_demos(Some(&hair), id(100), named));
        assert!(!all_demos(Some(&hair), id(1), named), "the hat's own card");
    }

    #[test]
    fn what_was_found_holds_for_one_inventory_and_one_finding_of_the_cards() {
        let cards = Arc::new(Groups::default());
        let known = Known {
            generation: 3,
            cards: Some(Arc::clone(&cards)),
            items: HashMap::new(),
        };
        assert!(known.holds_for(3, Some(&cards)));
        assert!(!known.holds_for(4, Some(&cards)));
        assert!(!known.holds_for(3, None));
        assert!(!known.holds_for(3, Some(&Arc::new(Groups::default()))));
    }

    #[test]
    fn the_icon_is_embedded() {
        assert!(crate::ui::icons::embedded(ICON));
    }
}
