//! What comes off along with a replaced card (Outfit Studio, Aurora's own;
//! the rule is `model::along`): when a piece gives way to another one, the
//! alpha and the HUD of its card come off in the same change, so that one
//! Undo puts all of it back. Every plan of the window passes here before it
//! is sent or shown (`complete`): a drop, a click, a card, the selection,
//! a look (`drag::plan`), the card's panel (`product::wear`), the Shuffle,
//! the whole set, a base. The window also keeps which alphas and HUDs the
//! user put on by hand (`put_on`), which then stay. The ghost of a drag
//! (`hint`) and the line under the board (`off_text`) say in a few words
//! what goes along.

use super::*;
use crate::world::outfit_studio::along::{self as rule, Along};

/// Adds to a planned change the alphas and HUDs that come off along with
/// the pieces it replaces; `asked`: the pieces the change is for, worn
/// already or not, which stay. A change that takes nothing off, as every
/// add, stays as it is.
pub(super) fn complete(view: &View, change: &mut board::Change, asked: &[Uuid]) {
    if change.remove.is_empty() {
        return;
    }
    let cards = variants::groups(view);
    Along {
        cards: &cards,
        worn: view.worn_set,
        pinned: view.pinned,
        by_hand: &view.data.by_hand,
    }
    .complete(change, asked);
}

/// What the Studio keeps of a change it sends: the alphas and HUDs that
/// come on by hand, without the piece they go with, and those that no
/// longer are (`Data::by_hand`). `asked` as for `complete`; none when
/// nothing about them changes.
pub(super) fn put_on(view: &View, change: &board::Change, asked: &[Uuid]) -> Option<Edit> {
    if change.wear.is_empty() {
        return None;
    }
    let apart = rule::apart(&variants::groups(view), &change.wear, asked);
    let known = view.data.by_hand.iter().any(|id| change.wear.contains(id));
    (known || !apart.is_empty()).then(|| Edit::PutOn(change.wear.clone(), apart))
}

/// What goes along in `change`, as the messages ask for it: "alpha", "hud"
/// or "both"; none when nothing does.
fn kinds(view: &View, change: &board::Change) -> Option<&'static str> {
    if change.along.is_empty() {
        return None;
    }
    let cards = variants::groups(view);
    let alphas = change.along.iter().filter(|id| rule::is_alpha(&cards, **id)).count();
    Some(match alphas {
        0 => "hud",
        n if n == change.along.len() => "alpha",
        _ => "both",
    })
}

/// The ghost's last line while a card is carried: "The old alpha and HUD
/// come off too".
pub(super) fn hint(view: &View, change: &board::Change) -> Option<String> {
    kinds(view, change).map(|what| aurora_i18n::tr!("outfit-studio-drop-along", what = what))
}

/// What a change took off, for the line under the board: the pieces by
/// name, then the alpha and the HUD in a word ("Off: Lila Dress, with the
/// alpha and the HUD."), which would only repeat the piece's name.
pub(super) fn off_text(view: &View, change: &board::Change) -> String {
    let pieces: Vec<Uuid> = change.remove.iter().copied().filter(|id| !change.along.contains(id)).collect();
    match kinds(view, change) {
        Some(what) if !pieces.is_empty() => {
            aurora_i18n::tr!("outfit-studio-msg-off-along", names = view.names(&pieces), what = what)
        }
        _ => aurora_i18n::tr!("outfit-studio-msg-off", names = view.names(&change.remove)),
    }
}
