//! The wardrobe's power tools (Outfit Studio, Aurora's own): cards picked
//! with Ctrl+click and Shift+click like the files of a file manager, the
//! bar under the cards that wears, sorts and marks them all at once, a
//! picked card dragged with the whole selection, and the worn body that the
//! "Fits my body" filter reads (`world::outfit_studio::fit`). A plain click
//! still wears its card.

use super::*;
use crate::world::outfit_studio::fit::{self, Brand};

/// The cards picked in the wardrobe, in the order they were picked, and the
/// card a Shift+click selects from: the last one clicked.
#[derive(Default)]
pub(super) struct Selection {
    ids: Vec<Uuid>,
    anchor: Option<Uuid>,
}

impl Selection {
    pub(super) fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub(super) fn len(&self) -> usize {
        self.ids.len()
    }

    pub(super) fn contains(&self, id: Uuid) -> bool {
        self.ids.contains(&id)
    }

    pub(super) fn ids(&self) -> &[Uuid] {
        &self.ids
    }

    pub(super) fn clear(&mut self) {
        self.ids.clear();
    }

    /// A click on the card `id` of `list`, the wardrobe in its order: Ctrl
    /// (Command on a Mac) adds the card or takes it out, Shift picks every
    /// card from the last one clicked to it; true for those, which wear
    /// nothing. A plain click empties the selection and becomes where the
    /// next Shift+click starts.
    pub(super) fn click(&mut self, list: &[Uuid], id: Uuid, modifiers: egui::Modifiers) -> bool {
        if modifiers.shift {
            self.range(list, id);
            true
        } else if modifiers.command {
            self.toggle(id);
            true
        } else {
            self.ids.clear();
            self.anchor = Some(id);
            false
        }
    }

    fn toggle(&mut self, id: Uuid) {
        match self.ids.iter().position(|i| *i == id) {
            Some(at) => {
                self.ids.remove(at);
            }
            None => self.ids.push(id),
        }
        self.anchor = Some(id);
    }

    /// The cards of `list` from the last one clicked to `id`, both in, in
    /// place of the selection; `id` alone when nothing was clicked before
    /// or that card left the list.
    fn range(&mut self, list: &[Uuid], id: Uuid) {
        let from = self.anchor.and_then(|a| list.iter().position(|i| *i == a));
        let to = list.iter().position(|i| *i == id);
        match (from, to) {
            (Some(from), Some(to)) => self.ids = list[from.min(to)..=from.max(to)].to_vec(),
            _ => {
                self.ids = vec![id];
                self.anchor = Some(id);
            }
        }
    }

    /// Lets go of the cards the wardrobe no longer lists (another filter or
    /// search, an item gone from the inventory).
    pub(super) fn retain_in(&mut self, list: &[Uuid]) {
        if self.ids.is_empty() {
            return;
        }
        let listed: HashSet<Uuid> = list.iter().copied().collect();
        self.ids.retain(|id| listed.contains(id));
    }
}

/// What dragging the card `id` carries: the whole selection when the card
/// is one of several picked, else the card alone.
pub(super) fn carried(selection: &Selection, id: Uuid) -> Carried {
    if selection.len() > 1 && selection.contains(id) {
        Carried::Items(selection.ids().to_vec())
    } else {
        Carried::Item(id)
    }
}

/// The brand of the worn body, read again once the inventory changed (the
/// Current Outfit is in it); the "Fits my body" filter follows it, and goes
/// with its pill when no body is found any more.
pub(super) fn worn_body(view: &View, st: &mut State) -> Option<Brand> {
    let generation = view.inv().generation;
    let body = match st.body {
        Some((seen, body)) if seen == generation => body,
        _ => {
            let worn: Vec<ItemInfo> = view
                .worn
                .iter()
                .filter(|w| !view.pinned.contains(&w.item))
                .filter_map(|w| view.info(w.item))
                .collect();
            let body = fit::worn_body(&worn);
            st.body = Some((generation, body));
            body
        }
    };
    if st.filter.fits.is_some() {
        st.filter.fits = body;
    }
    body
}

/// Escape lets go of the selection while the pointer is over the wardrobe.
pub(super) fn escape(ui: &egui::Ui, st: &mut State, area: Rect) {
    if !st.selection.is_empty()
        && ui.rect_contains_pointer(area)
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        st.selection.clear();
    }
}

/// The selection bar's height: one row, whatever it holds.
const BAR: f32 = 30.0;
/// The height of its buttons, and the side of its square ones.
const BUTTON: f32 = 24.0;
/// Room inside the bar at its ends, and between two of its controls.
const PAD: f32 = 6.0;
const SPACING: f32 = 4.0;
/// The check that opens the bar, as on a picked card (`paint_card`).
const MARK: f32 = 16.0;

/// The wardrobe's `room` between its cards and, while some of them are
/// picked, the bar at its foot (`bar`).
pub(super) fn split(st: &State, room: Rect) -> (Rect, Option<Rect>) {
    if st.selection.is_empty() {
        return (room, None);
    }
    let top = (room.bottom() - BAR).max(room.top());
    let cards = Rect::from_min_max(room.min, pos2(room.right(), (top - SPACING).max(room.top())));
    (cards, Some(Rect::from_min_max(pos2(room.left(), top), room.max)))
}

/// The slim bar under the cards while some are picked, in `rect`, on a wash
/// of the accent: how many (the keys that pick on hover), Wear all, then on the
/// right the menu of their categories and of the place they belong to,
/// favourite, and the cross that lets go of them. One row always: on a
/// short row Wear all keeps its icon alone. Every edit of the bar goes to
/// all the picked items in one save (`show`).
pub(super) fn bar(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect) {
    let ids = st.selection.ids().to_vec();
    let data = view.data;
    // lit as a lit filter pill: the accent's wash and its light edge
    let radius = ui.visuals().window_corner_radius;
    ui.painter().rect_filled(rect, radius, p.violet.gamma_multiply(0.18));
    ui.painter().rect_stroke(
        rect.shrink(0.5),
        radius,
        egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.35)),
        egui::StrokeKind::Inside,
    );
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(PAD, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center))
            .id_salt("outfit_studio_select_bar"),
    );
    row.spacing_mut().item_spacing.x = SPACING;
    widgets::glyph(&mut row, "square-check-filled", p.violet_light, MARK);
    row.add(
        egui::Label::new(
            RichText::new(aurora_i18n::tr!("outfit-studio-selected", count = ids.len()))
                .size(12.5)
                .strong()
                .color(p.ink),
        )
        .selectable(false),
    )
    .on_hover_ui(|ui| {
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-select-key-plain"))
                .size(11.5)
                .color(p.muted),
        );
        keys::rows(
            ui,
            p,
            &[
                (keys::Keys::CommandClick, aurora_i18n::tr!("outfit-studio-select-key-pick")),
                (keys::Keys::ShiftClick, aurora_i18n::tr!("outfit-studio-select-key-range")),
                (keys::Keys::Of(keys::Command::Close), aurora_i18n::tr!("outfit-studio-select-clear")),
            ],
        );
    });
    // Wear all, the bar's action; its words go first on a short row
    let wear = aurora_i18n::tr!("outfit-studio-wear-all");
    // under Always add nothing is swapped (`clash`)
    let wear_tip = if view.data.view.always_add {
        aurora_i18n::tr!("outfit-studio-wear-all-tip-adding")
    } else {
        aurora_i18n::tr!("outfit-studio-wear-all-tip")
    };
    let wear_width = widgets::action_button_keyed_content(&row, "shirt-filled", wear, None) + widgets::KEYED_PAD;
    let right = 3.0 * BUTTON + widgets::action_menu_button_width(&row, "") + 4.0 * SPACING;
    let short = row.available_width() < PAD + wear_width + SPACING + right;
    row.add_space(PAD);
    let worn = if short {
        widgets::action_button(
            &mut row,
            p,
            "shirt-filled",
            "",
            widgets::ActionKind::Primary,
            Vec2::new(BUTTON + 8.0, BUTTON),
        )
        .on_hover_text(format!("{wear}\n{wear_tip}"))
    } else {
        widgets::action_button(
            &mut row,
            p,
            "shirt-filled",
            wear,
            widgets::ActionKind::Primary,
            Vec2::new(0.0, BUTTON),
        )
        .on_hover_text(wear_tip)
    };
    // a product's card goes on whole, as a click wears it
    if worn.clicked() && !super::variants::wear_cards(row.ctx(), view, out, &ids, false, rect) {
        act(view, out, Carried::Items(ids.clone()), None, false);
    }
    // right to left: the cross at the end
    let mut clear = false;
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |row| {
        clear = widgets::icon_button_sized(row, p, "x", aurora_i18n::tr!("outfit-studio-select-clear"), true, BUTTON);
        let favorite = |id: Uuid| data.items.get(&id).is_some_and(|m| m.favorite);
        let all_favorite = ids.iter().all(|id| favorite(*id));
        if widgets::icon_toggle_sized(
            row,
            p,
            "star-filled",
            aurora_i18n::tr!("outfit-studio-select-favorite-tip"),
            all_favorite,
            BUTTON,
        ) {
            for id in ids.iter().filter(|id| favorite(**id) == all_favorite) {
                out.edits.push(Edit::Favorite(*id, !all_favorite));
            }
        }
        // the categories first, then where they belong; the place alone
        // while the user has made no category
        let belongs_tip = aurora_i18n::tr!("outfit-studio-select-belongs-tip");
        let tip = if data.categories.is_empty() {
            belongs_tip.to_string()
        } else {
            format!("{}\n{belongs_tip}", aurora_i18n::tr!("outfit-studio-select-categories-tip"))
        };
        let organise = widgets::action_menu_button(row, p, "tag-filled", "", false, BUTTON).on_hover_text(tip);
        menu::dropdown(&organise, p, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            if data.categories.is_empty() {
                belongs_menu(ui, p, view, &ids, out);
            } else {
                categories_menu(ui, p, data, &ids, out);
                menu::separator(ui, p);
                menu::submenu(
                    ui,
                    p,
                    "layout-grid-filled",
                    aurora_i18n::tr!("outfit-studio-move-to-place"),
                    true,
                    |ui| {
                        belongs_menu(ui, p, view, &ids, out);
                    },
                );
            }
        });
        clear |= super::variants::group_button(row, p, view, &ids, out, BUTTON);
    });
    if clear {
        st.selection.clear();
    }
    ui.add_space(4.0);
}

/// The user's categories with the picked items: checked when all of them
/// are in it, "2/5" when some are, and a click puts them all in, or takes
/// them all out when all were in.
fn categories_menu(ui: &mut egui::Ui, p: &Palette, data: &Data, ids: &[Uuid], out: &mut Out) {
    let has = |id: Uuid, c: &CategoryId| data.items.get(&id).is_some_and(|m| m.categories.contains(c));
    for c in &data.categories {
        let label = category_label(data, &c.id);
        let count = ids.iter().filter(|id| has(**id, &c.id)).count();
        let clicked = if count > 0 && count < ids.len() {
            menu::item_detail(ui, p, "tag-filled", &label, &format!("{count}/{}", ids.len()))
        } else {
            menu::check(ui, p, "tag-filled", &label, count == ids.len(), true)
        };
        if clicked {
            let on = count < ids.len();
            for id in ids.iter().filter(|id| has(**id, &c.id) != on) {
                out.edits.push(Edit::Category(*id, c.id.clone(), on));
            }
        }
    }
}

/// A picked item as the Belongs to menu reads it.
struct Placed {
    id: Uuid,
    /// A body part, an alpha layer or a HUD: its kind fixes its place, and
    /// no category's own place takes it.
    fixed: bool,
    own: Option<CategoryId>,
}

/// Where the picked items belong, like the menu of one item (`item_menu`):
/// automatic, a place of the look, or a category's own place; checked when
/// all of them are there.
fn belongs_menu(ui: &mut egui::Ui, p: &Palette, view: &View, ids: &[Uuid], out: &mut Out) {
    let data = view.data;
    let picked: Vec<Placed> = ids
        .iter()
        .filter_map(|id| {
            let info = view.info(*id)?;
            let point = view.points.get(id).copied();
            let (place, sure) = board::place_of(data, &info, point);
            Some(Placed {
                id: *id,
                // a HUD guessed from its name can still be moved by hand
                fixed: info.is_bodypart() || (!place.on_board() && sure == board::Sure::Fixed),
                own: board::own_place(data, &info, point),
            })
        })
        .collect();
    let chosen = |id: Uuid| data.items.get(&id).and_then(|m| m.place);
    let automatic = picked.iter().all(|it| chosen(it.id).is_none() && it.own.is_none());
    if menu::check(
        ui,
        p,
        "sparkles-filled",
        aurora_i18n::tr!("outfit-studio-belongs-auto"),
        automatic,
        true,
    ) {
        for it in &picked {
            out.edits.push(Edit::Place(it.id, None));
            if let Some(own) = &it.own {
                out.edits.push(Edit::Category(it.id, own.clone(), false));
            }
        }
    }
    for target in Place::LEFT.into_iter().chain(Place::RIGHT) {
        let all = !picked.is_empty() && picked.iter().all(|it| chosen(it.id) == Some(target));
        if menu::check(ui, p, place_icon(target), &place_label(target), all, true) {
            for it in &picked {
                out.edits.push(Edit::Place(it.id, Some(target)));
            }
        }
    }
    let movable: Vec<&Placed> = picked.iter().filter(|it| !it.fixed).collect();
    if movable.is_empty() {
        return;
    }
    for c in data.categories.iter().filter(|c| c.place) {
        let all = movable.iter().all(|it| it.own.as_ref() == Some(&c.id));
        if menu::check(ui, p, "tag-filled", &category_label(data, &c.id), all, true) {
            for it in &movable {
                out.edits.push(Edit::Place(it.id, None));
                out.edits.push(Edit::Category(it.id, c.id.clone(), true));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn with(shift: bool, command: bool) -> egui::Modifiers {
        egui::Modifiers {
            shift,
            command,
            ctrl: command,
            ..Default::default()
        }
    }

    #[test]
    fn ctrl_picks_and_unpicks_and_a_plain_click_lets_go() {
        let list = [id(1), id(2), id(3), id(4)];
        let mut s = Selection::default();
        assert!(s.click(&list, id(2), with(false, true)));
        assert!(s.click(&list, id(4), with(false, true)));
        assert_eq!(s.ids(), [id(2), id(4)]);
        assert!(s.click(&list, id(2), with(false, true)));
        assert_eq!(s.ids(), [id(4)]);
        assert!(!s.click(&list, id(3), egui::Modifiers::default()), "a plain click wears its card");
        assert!(s.is_empty());
    }

    #[test]
    fn shift_picks_the_cards_from_the_last_one_clicked_in_the_lists_order() {
        let list = [id(1), id(2), id(3), id(4), id(5)];
        let mut s = Selection::default();
        assert!(s.click(&list, id(3), with(true, false)), "nothing clicked before: the card alone");
        assert_eq!(s.ids(), [id(3)]);
        assert!(!s.click(&list, id(4), egui::Modifiers::default()));
        assert!(s.click(&list, id(2), with(true, false)));
        assert_eq!(s.ids(), [id(2), id(3), id(4)], "backwards too, in the list's order");
        assert!(s.click(&list, id(5), with(true, false)), "from the same start again");
        assert_eq!(s.ids(), [id(4), id(5)]);
    }

    #[test]
    fn the_selection_keeps_only_listed_cards_and_carries_itself_from_a_picked_card() {
        let list = [id(1), id(2), id(3)];
        let mut s = Selection::default();
        s.click(&list, id(1), with(false, true));
        s.click(&list, id(3), with(false, true));
        assert_eq!(carried(&s, id(3)), Carried::Items(vec![id(1), id(3)]));
        assert_eq!(carried(&s, id(2)), Carried::Item(id(2)), "a card outside the selection goes alone");
        s.retain_in(&[id(2), id(3)]);
        assert_eq!(s.ids(), [id(3)]);
        assert_eq!(carried(&s, id(3)), Carried::Item(id(3)), "one card is a card");
    }
}
