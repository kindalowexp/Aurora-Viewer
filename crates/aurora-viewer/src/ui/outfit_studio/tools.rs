//! The Studio's tools (Aurora's own): the menu beside its settings, and
//! "Create an alpha for this" in the menu of a card. Both start the drawing
//! of an alpha layer on the avatar (`app::alpha_paint`, `paint`); the one
//! made for a card goes on and off with it
//! (`world::outfit_studio::drawn_alphas`).

use super::*;
use crate::world::outfit_studio::variants as cards;

const ICON: &str = "tools";
const ALPHA_ICON: &str = "brush";
const MENU_WIDTH: f32 = 230.0;
/// How long after the last sign of a card on its way (its size still being
/// picked, its objects still coming) the drawing asked with it is let go.
const WEAR_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The card an alpha is drawn for.
#[derive(Clone, Debug)]
pub struct DrawFor {
    /// The card's name.
    pub name: String,
    /// The version worn, in whose folder the alpha goes.
    pub piece: Uuid,
    pub place: Place,
    /// Its versions.
    pub pieces: Vec<Uuid>,
    /// All that comes with it.
    pub items: Vec<Uuid>,
    /// Its alphas that are on.
    pub alphas_worn: Vec<Uuid>,
}

/// The tools' button on the top bar and its menu.
pub(super) fn button(ui: &mut egui::Ui, p: &Palette, out: &mut Out, size: Vec2) {
    let key = egui::Id::unique("outfit_studio_tools_open");
    let was_open = ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let kind = if was_open {
        widgets::ActionKind::SoftAccent
    } else {
        widgets::ActionKind::Flat
    };
    let resp = widgets::action_button(ui, p, ICON, "", kind, size).on_hover_text(aurora_i18n::tr!("outfit-studio-tools"));
    let open = menu::dropdown_placed(
        &resp,
        p,
        egui::PopupCloseBehavior::CloseOnClick,
        Some((egui::RectAlign::BOTTOM_END, 4.0)),
        |ui| {
            ui.set_min_width(MENU_WIDTH);
            let label = aurora_i18n::tr!("outfit-studio-tools-alpha");
            if menu::item_tip(ui, p, ALPHA_ICON, label, true, aurora_i18n::tr!("outfit-studio-tools-alpha-tip")) {
                out.requests.push(Request::DrawAlpha(None));
            }
        },
    );
    if open != was_open {
        ui.ctx().data_mut(|d| d.insert_temp(key, open));
    }
}

/// "Create an alpha for this" of the item `id` on `place`. It is drawn
/// around the piece on the body: a card that is not worn goes on first, as
/// its Wear row does it (`once_worn`). An alpha, a HUD and a body part have
/// none. It goes on and off with a card only while versions are grouped
/// into cards.
pub(super) fn menu_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid, place: Place) {
    if !place.on_board() || view.info(id).is_none_or(|info| info.is_bodypart()) {
        return;
    }
    let card = draw_for(view, id, place);
    let tip = if card.is_some() {
        aurora_i18n::tr!("outfit-studio-card-alpha-tip")
    } else {
        aurora_i18n::tr!("outfit-studio-card-alpha-wears-tip")
    };
    let label = aurora_i18n::tr!("outfit-studio-card-alpha");
    let grouped = !view.data.view.separate_variants;
    let tip = if grouped {
        tip.to_owned()
    } else {
        aurora_i18n::tr!(
            "outfit-studio-card-alpha-grouping-tip",
            setting = aurora_i18n::tr!("outfit-studio-variant-grouping")
        )
        .to_string()
    };
    if !menu::item_tip(ui, p, ALPHA_ICON, label, grouped, &tip) {
        return;
    }
    if card.is_some() {
        out.requests.push(Request::DrawAlpha(card));
        return;
    }
    if !super::variants::wear_row(ui.ctx(), view, out, id, false)
        && let Some(spot) = view.spot(id)
    {
        act(view, out, Carried::Item(id), Some(spot), false);
    }
    out.draw = Some((id, place));
}

/// Starts the drawing asked for a card that was not worn, once its piece
/// is on the avatar.
pub(super) fn once_worn(ctx: &egui::Context, view: &View, st: &mut State, out: &mut Out) {
    let Some((id, place, since)) = &mut st.draw_next else {
        return;
    };
    if super::variants::picking(ctx) || !st.moving.coming.is_empty() {
        *since = std::time::Instant::now();
    }
    if view.data.view.separate_variants {
        st.draw_next = None;
        return;
    }
    let on_its_way = |id: &Uuid| st.moving.coming.iter().any(|(item, _)| item == id);
    match draw_for(view, *id, *place) {
        Some(card) if !on_its_way(&card.piece) => out.requests.push(Request::DrawAlpha(Some(card))),
        _ if since.elapsed() < WEAR_WAIT => return,
        _ => {}
    }
    st.draw_next = None;
}

/// The card of the item `id` as it is worn now; none while nothing of it is.
fn draw_for(view: &View, id: Uuid, place: Place) -> Option<DrawFor> {
    let on = |id: &Uuid| view.worn_set.contains(id);
    let groups = view.world.outfit_studio.variants(view.inv());
    let Some(group) = groups.card_of(id) else {
        return on(&id).then(|| DrawFor {
            name: view.name(id),
            piece: id,
            place,
            pieces: vec![id],
            items: vec![id],
            alphas_worn: Vec::new(),
        });
    };
    // an extra with a card of its own (a dress's boots) has its own alphas
    let alone = super::variants::alone_of(group, id);
    let card = super::variants::panel_group(group, alone)?;
    let piece = [id].iter().chain(&card.members).copied().find(on)?;
    Some(DrawFor {
        name: super::variants::title(view, group, alone, piece),
        piece,
        place,
        items: cards::items_of(&card),
        alphas_worn: card.alphas.iter().copied().filter(on).collect(),
        pieces: card.members.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icons_of_the_tools_are_embedded() {
        for icon in [ICON, ALPHA_ICON] {
            assert!(crate::ui::icons::embedded(icon), "{icon} is not embedded");
        }
    }
}
