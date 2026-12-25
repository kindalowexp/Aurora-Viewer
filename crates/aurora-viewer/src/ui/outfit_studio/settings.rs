//! The Outfit Studio's settings (Aurora's own): the menu of the gear at the
//! right end of the top bar (`top_bar`). Each feature that has a choice
//! draws its own rows in it, in groups parted by a line: how a drop adds
//! to what is worn (`clash`), the folders hidden from the Studio
//! (`hidden`) and the cards hidden one by one, the objects it takes for
//! furniture (`furniture`), the boxes (`unpack`) and the demos (`demos`) it
//! leaves out, and the versions of an item worn by themselves (`variants`). A row that needs
//! more room opens a dialog of its feature's own. Everything here is kept
//! in the Studio's file on this computer, never in the inventory.

use super::*;

/// The gear's menu. It stays open while its switches are flipped
/// (`menu::check` closes it, `menu::toggle` does not: each row chooses).
pub(super) fn menu(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    super::clash::settings(ui, p, view, st, out);
    menu::separator(ui, p);
    super::hidden::settings(ui, p, view, st, out);
    menu::separator(ui, p);
    super::furniture::settings(ui, p, view, st, out);
    super::unpack::settings(ui, p, view, st, out);
    super::demos::settings(ui, p, view, st, out);
    menu::separator(ui, p);
    super::variants::settings(ui, p, view, st, out);
}
