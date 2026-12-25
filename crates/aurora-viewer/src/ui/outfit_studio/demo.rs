//! What the modes of `AURORA_DEMO_OUTFIT_STUDIO` open over the wardrobe
//! (docs/TESTING.md): a card's pick panel, as a click opens it, or its
//! menu, as a right click does, or the dialog of a version of the user's
//! own.

use super::*;
use crate::world::outfit_studio::demo::{DRESS, HAIR, KIT};

/// What is still to open, or the menu kept open, on the card of this name.
pub(super) enum Open {
    Panel(&'static str),
    Menu {
        card: &'static str,
        shown: bool,
    },
    /// "Make my own version" (`my_versions`).
    Version(&'static str),
}

/// What `mode` opens.
pub(super) fn of(mode: &str) -> Option<Open> {
    match mode {
        "product" => Some(Open::Panel(DRESS)),
        "product-hair" => Some(Open::Panel(HAIR)),
        "product-kit" => Some(Open::Panel(KIT)),
        "menu" => Some(Open::Menu { card: DRESS, shown: false }),
        "version" => Some(Open::Version(DRESS)),
        _ => None,
    }
}

/// Opens what the mode asks for on the card `id`, once it is drawn at
/// `rect` under its `name`.
#[allow(clippy::too_many_arguments)]
pub(super) fn on_card(ui: &egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, id: Uuid, name: &str, rect: Rect) {
    match &mut st.demo_open {
        Some(Open::Panel(card)) if *card == name => {
            variants::open_for(ui.ctx(), id, rect);
            st.demo_open = None;
        }
        Some(Open::Version(card)) if *card == name => {
            my_versions::open_for(ui.ctx(), view, id);
            st.demo_open = None;
        }
        Some(Open::Menu { card, shown }) if *card == name => {
            let menu_id = egui::Id::unique("outfit_studio_demo_menu");
            if !std::mem::replace(shown, true) {
                egui::Popup::open_id(ui.ctx(), menu_id);
            }
            menu::context_menu_at(ui, menu_id, rect.center(), p, |ui| menus::rows(ui, p, view, out, id, rect));
        }
        _ => {}
    }
}
