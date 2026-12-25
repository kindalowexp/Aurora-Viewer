//! The Looks tab of the Studio's wardrobe: the saved looks of My Outfits as
//! picture cards filling the column, each with the look's own picture edge
//! to edge (else a mosaic of its pieces' pictures, else its placeholder),
//! its name on two lines, how many wearables it holds and a "Worn" mark
//! when the outfit is that look (only one look at a time, `worn_look`), a
//! weaker "All of it on" when all of it is worn inside a bigger outfit; the
//! cards as large as the wardrobe's card size; a look opened over the
//! wardrobe, every piece of it a large card worn on its own; and the look
//! managed from its menu, on the card's hover button or a right click:
//! updated with what is worn, renamed, duplicated or moved to the Trash.
//! The changes are the outfit actions the Appearance window sends for the
//! same commands (`Action::SaveStaged`, `Action::Category` with a rename or
//! a move to the Trash), so the viewer checks them the same way
//! (`appearance::category_plan`, `staged_save`). "Save as an outfit" under
//! the name of a look asks first whether to replace it.
//! when all of them are on; a look opened over the wardrobe, every piece of
//! it a large card worn on its own, pieces dropped on it added and each one
//! taken out with its card's button, without wearing it (`look_edit`); and
//! the look managed from its menu, on
//! on the look being worn (a quieter check on a look whose pieces are all
//! on among others: a smaller look inside the one worn); a look opened over
//! the wardrobe, every piece of
//! it a large card worn on its own; and the look managed from its menu, on
//! the card's hover button or a right click: updated with what is worn,
//! renamed, duplicated or moved to the Trash. The changes are the outfit
//! actions the Appearance window sends for the same commands
//! (`Action::SaveStaged`, `Action::Category` with a rename or a move to the
//! Trash), so the viewer checks them the same way (`appearance::category_plan`,
//! `staged_save`). "Save as an outfit" under the name of a look asks first
//! whether to replace it.

use super::search::Search;
use super::*;
use crate::world::outfit_studio::looks as look_model;
use aurora_net::outfits::categories::Update;
use std::time::{Duration, Instant};

/// The width a card of the Looks tab aims at at the Medium card size: the
/// row holds the column count nearest to it, then the cards stretch to fill
/// the row (two cards of about 175 points in a 360-point wardrobe, three
/// from 466 points).
const LOOK_CARD: f32 = 150.0;
/// The same at the Small and Large card sizes (`look_columns`).
const LOOK_CARD_SMALL: f32 = 110.0;
const LOOK_CARD_LARGE: f32 = 220.0;
/// The least room under a card's picture for two lines of its name;
/// `name_height` measures them in the font as the user scales it.
const LOOK_NAME: f32 = 36.0;
/// A card's name, as on the wardrobe's large cards.
const NAME_SIZE: f32 = 12.5;
/// Between a card's name and its edges: above and below, left and right,
/// as on the wardrobe's cards.
const NAME_PAD: f32 = 4.0;
const NAME_INSET: f32 = 6.0;
/// The accent along the foot of a worn card's picture, as on the
/// wardrobe's cards.
const WORN_BAR: f32 = 3.0;
/// The height of a chip over a picture (how many pieces, the place,
/// "Worn"), and its margin from the picture's edges.
const CHIP: f32 = 20.0;
const CHIP_MARGIN: f32 = 6.0;
/// The side of the buttons over a look's card while the pointer is on it.
const HOVER_BUTTON: f32 = 24.0;
/// The gap between the pieces of a look's mosaic.
const MOSAIC_GAP: f32 = 2.0;
/// A look's mosaic is chosen again at least this often: its pieces'
/// pictures are found as the inventory and its product pictures load.
const MOSAIC_FRESH: Duration = Duration::from_secs(2);
/// How long a card takes to light under the pointer, and to go out.
const LIGHT_TIME: f32 = 0.12;
/// The accent laid over a card while the pointer presses it.
const PRESSED_WASH: f32 = 0.14;
/// The height of the fade over a row of cards cut by the column's edge,
/// telling that the list goes on that way.
const EDGE_FADE: f32 = 26.0;

/// What a look's card says of the worn outfit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum WornMark {
    /// A piece of it at least is not worn (or it holds none).
    None,
    /// Every piece of it is on, among other clothes it does not hold: a
    /// smaller look inside the one worn. A quiet check, so that two looks
    /// never both read as the one worn.
    AllOn,
    /// Every piece of it is on, and every piece worn on the look's places
    /// is one of its own (the body, the alphas and the HUDs aside, which a
    /// look leaves as they are): the look being worn. The accent's "Worn".
    Wearing,
}

/// Where the rows of cards met the column's edges, as `cards` drew them:
/// the room they scroll in, and whether a row was cut at its top or
/// bottom.
#[derive(Clone, Copy, Default)]
struct Cut {
    room: Option<Rect>,
    above: bool,
    below: bool,
}

/// A question about a look, asked in a dialog.
enum Ask {
    /// The look and the name being typed.
    Rename(Uuid, String),
    /// "Update with what I wear".
    Update(Uuid),
    Delete(Uuid),
    /// "Save as an outfit" under this look's name, the name typed.
    SameName(Uuid, String),
}

impl Ask {
    fn folder(&self) -> Uuid {
        match self {
            Ask::Rename(folder, _) | Ask::Update(folder) | Ask::Delete(folder) | Ask::SameName(folder, _) => *folder,
        }
    }
}

#[derive(Default)]
pub(super) struct Looks {
    /// The look opened over the wardrobe, every wearable of it shown.
    open: Option<Uuid>,
    contents: look_model::Contents,
    /// The looks shown, for (inventory generation, search).
    list: Option<((u64, String), Arc<Vec<(Uuid, String)>>)>,
    /// The search the cards were last shown for: a new one starts them at
    /// the top again (`turned`).
    seen: Option<String>,
    ask: Option<Ask>,
    /// The pieces the card of a look without a picture shows (`mosaic_of`),
    /// with the inventory generation and the time they were chosen.
    mosaics: HashMap<Uuid, (u64, Instant, Vec<Uuid>)>,
    /// The saved look the worn outfit is: the one look marked worn.
    worn: super::worn_look::WornLook,
}

impl Looks {
    /// The window closed: no dialog is left waiting for it.
    pub(super) fn closed(&mut self) {
        self.ask = None;
    }

    /// The looks whose name holds the words of `typed`, by name; listed again only
    /// when the inventory or the search changes.
    fn shown(&mut self, inv: &Inventory, typed: &str) -> Arc<Vec<(Uuid, String)>> {
        if self
            .list
            .as_ref()
            .is_none_or(|((generation, search), _)| *generation != inv.generation || search != typed)
        {
            let words = Search::new(typed);
            let list = super::looks(inv).into_iter().filter(|(_, name)| words.finds(name)).collect();
            self.list = Some(((inv.generation, typed.to_string()), Arc::new(list)));
        }
        self.list.as_ref().map(|(_, list)| list.clone()).unwrap_or_default()
    }
}

/// A saved look of My Outfits, as `looks` lists them: moved to the Trash or
/// out of My Outfits, it is one no longer.
fn is_look(inv: &Inventory, folder: Uuid) -> bool {
    inv.folders
        .get(&folder)
        .is_some_and(|f| f.info.type_default == FT_OUTFIT && !f.library)
        && appearance::system_folder(inv, FT_MY_OUTFITS).is_some_and(|my| actions::under(inv, folder, my))
}

/// What a look saved from the worn outfit holds, as "Save as an outfit"
/// saves it: the worn originals, body parts included, the viewer's bridge
/// left out.
fn worn_items(worn: &[WornItem], pinned: &HashSet<Uuid>) -> Vec<Uuid> {
    worn.iter().map(|w| w.item).filter(|id| !pinned.contains(id)).collect()
}

/// "Save as an outfit" under `name`: when a look of My Outfits already has
/// that name, the dialog asks whether to replace it or to save a new one,
/// and true is returned; false, nothing to ask, the save goes on.
pub(super) fn ask_same_name(st: &mut State, inv: &Inventory, name: &str) -> bool {
    match look_model::named(&super::looks(inv), name) {
        Some(folder) => {
            st.looks.ask = Some(Ask::SameName(folder, name.to_string()));
            true
        }
        None => false,
    }
}

/// A look is opened over the Looks tab's wardrobe: it takes in what is let
/// go of on it, a worn piece carried from the board included, so the
/// wardrobe's Take off zone stands aside (`look_edit::drop_zone`).
pub(super) fn takes_drops(st: &State) -> bool {
    st.tab == 1 && st.looks.open.is_some()
}

pub(super) fn look_wardrobe(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    st.looks.worn.refresh(ui.ctx(), view);
    if let Some(folder) = st.looks.open {
        if is_look(view.inv(), folder) {
            open_look(ui, p, view, st, out, folder);
            return;
        }
        st.looks.open = None;
    }
    // the card size menu ends the row, flush with the cards, as on the
    // Items tab; the search takes the rest
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = super::filters::ROW_GAP;
            super::filters::menu_face(ui, p, &mut |ui| super::cards::card_size_menu(ui, p, view, out));
            let width = ui.available_width();
            let search = widgets::search_field(ui, p, &mut st.search, aurora_i18n::tr!("outfit-studio-search-looks"), width);
            keys::find(ui, p, &search, st.search.is_empty());
        });
    });
    ui.add_space(4.0);
    let list = st.looks.shown(view.inv(), st.search.trim());
    if list.is_empty() {
        no_look(ui, p, &mut st.search);
        return;
    }
    let size = view.data.view.card_size;
    let area = ui.available_rect_before_wrap();
    let mut cut = Cut::default();
    let top = super::turned(&mut st.looks.seen, &st.search);
    cards_sized(ui, "outfit_studio_looks", list.len(), size, top, |ui, rect, index| {
        let (folder, name) = &list[index];
        look_card(ui, p, view, st, out, rect, *folder, name);
        let room = ui.clip_rect();
        let seen = cut.room.map_or(room, |r| r.union(room));
        cut.room = Some(seen);
        cut.above |= rect.top() < room.top() - 0.5;
        cut.below |= rect.bottom() > room.bottom() + 0.5;
    });
    super::cards::zoom(ui, size, out, area);
    edge_fades(ui, p, cut);
}

/// The Looks tab with no look to show: while searching, that none matches
/// and a button to let go of the search; else what the tab is for and how
/// to fill it.
fn no_look(ui: &mut egui::Ui, p: &Palette, search: &mut String) {
    const GLYPH: &str = "Inv_LookFolderClosed";
    if search.trim().is_empty() {
        let hint = aurora_i18n::tr!("outfit-studio-no-looks-hint");
        super::filters::empty_column(ui, p, GLYPH, aurora_i18n::tr!("outfit-studio-no-looks"), hint, &mut |_| {});
        return;
    }
    let typed = format!("“{}”", search.trim());
    let title = aurora_i18n::tr!("outfit-studio-no-looks-match");
    super::filters::empty_column(ui, p, GLYPH, title, &typed, &mut |ui| {
        let label = aurora_i18n::tr!("outfit-studio-clear-search");
        if widgets::action_button(ui, p, "x", label, widgets::ActionKind::Flat, Vec2::ZERO).clicked() {
            search.clear();
        }
    });
}

/// A fade over a row of cards cut by the top or the bottom of the column,
/// into the window's own face, so that a half card reads as "more this
/// way" and not as a card drawn wrong. None once the list is scrolled to
/// that end.
fn edge_fades(ui: &egui::Ui, p: &Palette, cut: Cut) {
    let Some(room) = cut.room else {
        return;
    };
    let face = p.panel.gamma_multiply(p.panel_alpha as f32 / 255.0);
    let band = EDGE_FADE.min(room.height() / 3.0);
    let painter = ui.painter_at(room);
    let fade = |top: f32, bottom: f32, top_color: egui::Color32, bottom_color: egui::Color32| {
        let v = |x: f32, y: f32, color: egui::Color32| egui::epaint::Vertex {
            pos: pos2(x, y),
            uv: egui::epaint::WHITE_UV,
            color,
        };
        let mut m = egui::epaint::Mesh::default();
        m.vertices.extend([
            v(room.left(), top, top_color),
            v(room.right(), top, top_color),
            v(room.right(), bottom, bottom_color),
            v(room.left(), bottom, bottom_color),
        ]);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(m));
    };
    if cut.above {
        fade(room.top(), room.top() + band, face, egui::Color32::TRANSPARENT);
    }
    if cut.below {
        fade(room.bottom() - band, room.bottom(), egui::Color32::TRANSPARENT, face);
    }
}

/// What a look's card says of the worn outfit: the look the outfit is, as
/// the spotlight recognises it (`worn_look`), reads "Worn"; one whose
/// pieces are all on inside a bigger outfit gets the quiet check, so that
/// two looks never both read as the one worn.
fn worn_mark(wear: model::worn_look::Wear) -> WornMark {
    match wear {
        model::worn_look::Wear::Worn => WornMark::Wearing,
        model::worn_look::Wear::AllOn => WornMark::AllOn,
        model::worn_look::Wear::Off => WornMark::None,
    }
}

/// Where the cards of the Looks tab go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    /// The rows' width: the whole width, less the scroll bar's strip when
    /// the cards scroll.
    width: f32,
    columns: usize,
    /// A card's width, and the side of its picture.
    card: f32,
    rows: usize,
}

/// The columns of a row `width` wide for look cards of `size`: the count
/// nearest to cards of the size's width, Small at least one more than
/// Medium and Large one fewer where the width allows, so that every step of
/// the menu or of the wheel shows, as on the item cards (`cards::columns`).
fn look_columns(width: f32, size: model::CardSize) -> usize {
    let natural = |target: f32| (((width + CARD_GAP) / (target + CARD_GAP)).round() as usize).max(1);
    let medium = natural(LOOK_CARD);
    match size {
        model::CardSize::Small => natural(LOOK_CARD_SMALL).max(medium + 1),
        model::CardSize::Medium => medium,
        model::CardSize::Large => natural(LOOK_CARD_LARGE).min(medium.saturating_sub(1).max(1)),
    }
}

/// Lays `count` cards of `size` out in a room `width` by `height`: the
/// column count of the size (`look_columns`), the cards stretched so that
/// a row fills the width exactly, `name` the room under each picture. The
/// scroll bar's `strip` is given up only when the cards need to scroll, so
/// a short list leaves no empty strip at the right.
fn layout(width: f32, height: f32, strip: f32, count: usize, size: model::CardSize, name: f32) -> Layout {
    let fit = |width: f32| {
        let columns = look_columns(width, size);
        let card = ((width - CARD_GAP * (columns as f32 - 1.0)) / columns as f32).max(1.0);
        Layout {
            width,
            columns,
            card,
            rows: count.div_ceil(columns),
        }
    };
    let whole = fit(width);
    let tall = whole.rows as f32 * (whole.card + name + CARD_GAP) - CARD_GAP;
    if tall <= height { whole } else { fit((width - strip).max(1.0)) }
}

/// The room under a card's picture: two lines of its name and their
/// margins.
fn name_height(ui: &egui::Ui) -> f32 {
    let row = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(NAME_SIZE)));
    (2.0 * row + 2.0 * NAME_PAD).max(LOOK_NAME)
}

/// `cards_sized` at the Medium card size.
fn cards(ui: &mut egui::Ui, salt: &str, count: usize, cell: impl FnMut(&mut egui::Ui, Rect, usize)) {
    cards_sized(ui, salt, count, model::CardSize::Medium, false, cell);
}

/// Lays `count` cards of `size` out in rows that fill the width (`layout`),
/// each a square picture with the room of its name under it, the rows as
/// far apart as the columns; only the rows in sight drawn. `top` shows the
/// first row, wherever the list was scrolled.
fn cards_sized(
    ui: &mut egui::Ui,
    salt: &str,
    count: usize,
    size: model::CardSize,
    top: bool,
    mut cell: impl FnMut(&mut egui::Ui, Rect, usize),
) {
    let name = name_height(ui);
    let lay = layout(
        ui.available_width(),
        ui.available_height(),
        widgets::scroll_strip(ui),
        count,
        size,
        name,
    );
    let height = lay.card + name;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let mut area = crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false]);
        if top {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show_rows(ui, height, lay.rows, |ui, range| {
            for row in range {
                let (row_rect, _) = ui.allocate_exact_size(Vec2::new(lay.width, height), Sense::hover());
                for col in 0..lay.columns {
                    let index = row * lay.columns + col;
                    if index >= count {
                        break;
                    }
                    let rect = Rect::from_min_size(
                        row_rect.min + Vec2::new(col as f32 * (lay.card + CARD_GAP), 0.0),
                        Vec2::new(lay.card, height),
                    );
                    cell(ui, rect, index);
                }
            }
        });
    });
}

/// A saved look as a card: its picture (or the mosaic of its pieces), its
/// name, how many wearables it holds, the worn mark when the outfit is this
/// look (a weaker one when all of it is on inside a bigger outfit), and
/// while the pointer is on it, the buttons that open it and its menu. A
/// click wears it, keeping the body; a drag carries it to the look.
#[allow(clippy::too_many_arguments)]
fn look_card(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, folder: Uuid, name: &str) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_look", folder)), Sense::click_and_drag());
    let art = look_art(st, view, p, folder);
    let outfit = st.looks.worn.look();
    let (count, mark) = {
        let contents = st.looks.contents.of(view.inv(), folder);
        (
            contents.len(),
            worn_mark(model::worn_look::wear(folder, contents, view.worn_set, outfit)),
        )
    };
    // the buttons over the picture's top right corner: while the pointer is
    // on the card, and while the menu of the second is open, which is shown
    // only with its button
    let pic = picture_square(rect);
    let more_id = egui::Id::unique(("outfit_studio_look_more", folder));
    let menu_open = egui::Popup::is_id_open(ui.ctx(), more_id.with("popup"));
    let more_rect = Rect::from_min_size(
        pos2(pic.right() - CHIP_MARGIN - HOVER_BUTTON, pic.top() + CHIP_MARGIN),
        Vec2::splat(HOVER_BUTTON),
    );
    let open_rect = more_rect.translate(Vec2::new(-(HOVER_BUTTON + 4.0), 0.0));
    let pointer_on = ui.rect_contains_pointer(rect) && egui::DragAndDrop::payload::<Carry>(ui.ctx()).is_none();
    let buttons = (pointer_on || menu_open).then(|| {
        (
            ui.interact(open_rect, egui::Id::unique(("outfit_studio_look_open", folder)), Sense::click()),
            ui.interact(more_rect, more_id, Sense::click()),
        )
    });
    let on_button = buttons.as_ref().is_some_and(|(open, more)| open.hovered() || more.hovered());
    let light = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("lit"), resp.hovered() || on_button || menu_open, LIGHT_TIME);
    let pressed = resp.is_pointer_button_down_on() && !on_button;
    paint_look_card(ui, p, rect, &art, name, count, mark, light, pressed);
    if let Some((open, more)) = buttons {
        hover_button(ui, p, open_rect, "eye-filled", open.hovered());
        hover_button(ui, p, more_rect, "dots-filled", more.hovered() || menu_open);
        if open.on_hover_text(aurora_i18n::tr!("outfit-studio-look-show")).clicked() {
            st.looks.open = Some(folder);
        }
        let more = more.on_hover_text(aurora_i18n::tr!("outfit-studio-look-more"));
        menu::dropdown(&more, p, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            look_menu(ui, p, view, st, out, folder, name, true);
        });
    }
    // the tooltip names the first pieces: built only under the pointer
    let resp = if resp.hovered() {
        let mut tip = name.to_string();
        if count > 0 {
            tip.push_str(&format!("\n{}", aurora_i18n::tr!("outfit-studio-look-count", count = count)));
        }
        match mark {
            WornMark::Wearing => tip.push_str(&format!("\n{}", aurora_i18n::tr!("outfit-studio-look-is-worn"))),
            WornMark::AllOn => tip.push_str(&format!("\n{}", aurora_i18n::tr!("outfit-studio-look-all-on-tip"))),
            WornMark::None => {}
        }
        let pieces = view.names(st.looks.contents.of(view.inv(), folder));
        if !pieces.is_empty() {
            tip.push_str(&format!("\n{pieces}"));
        }
        tip.push_str(&format!("\n{}", aurora_i18n::tr!("outfit-studio-look-tip")));
        resp.on_hover_text(tip)
    } else {
        resp
    };
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Look(folder),
                from_board: false,
            },
        );
    }
    if resp.clicked() {
        act(view, out, Carried::Look(folder), Some(Spot::Place(Place::Top)), false);
    }
    menu::context_menu(&resp, p, |ui| look_menu(ui, p, view, st, out, folder, name, true));
}

/// A button over a card's picture, painted: on the panel's colour so it
/// reads over any picture, in the accent under the pointer.
pub(super) fn hover_button(ui: &egui::Ui, p: &Palette, rect: Rect, icon: &str, lit: bool) {
    let (face, ink) = if lit {
        (p.violet, p.on_accent)
    } else {
        (p.panel.gamma_multiply(0.88), p.ink)
    };
    ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, face);
    paint_glyph(ui, icon, rect.shrink(5.0), ink);
}

/// The menu of a look, on its card (`card`) or in the header of the opened
/// look: wear it, then manage it. Every change of the inventory waits for
/// the outfit change in progress, as the app takes none meanwhile.
#[allow(clippy::too_many_arguments)]
fn look_menu(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, folder: Uuid, name: &str, card: bool) {
    if menu::item(ui, p, "shirt-filled", aurora_i18n::tr!("outfit-studio-look-wear")) {
        act(view, out, Carried::Look(folder), Some(Spot::Place(Place::Top)), false);
    }
    if menu::item(ui, p, "Inv_BodyShape", aurora_i18n::tr!("outfit-studio-look-body")) {
        act(view, out, Carried::Look(folder), Some(Spot::Place(Place::Body)), false);
    }
    // the look as a base outfit of the Body place, and its AO set (`bases`)
    super::bases::look_menu_rows(ui, p, view, st, out, folder);
    menu::separator(ui, p);
    if menu::item_if(ui, p, "replace-filled", aurora_i18n::tr!("outfit-studio-look-replace"), !view.busy) {
        out.requests.push(Request::Change {
            action: Action::Wear(folder, false),
            label: name.to_string(),
        });
    }
    if menu::item_if(ui, p, "plus", aurora_i18n::tr!("outfit-studio-look-add"), !view.busy) {
        out.requests.push(Request::Change {
            action: Action::Wear(folder, true),
            label: name.to_string(),
        });
    }
    menu::separator(ui, p);
    if card && menu::item(ui, p, "eye-filled", aurora_i18n::tr!("outfit-studio-look-show")) {
        st.looks.open = Some(folder);
    }
    let wearing = !worn_items(view.worn, view.pinned).is_empty();
    if menu::item_if(
        ui,
        p,
        "device-floppy-filled",
        aurora_i18n::tr!("outfit-studio-look-update"),
        !view.busy && wearing,
    ) {
        st.looks.ask = Some(Ask::Update(folder));
    }
    if menu::item_if(ui, p, "pencil-filled", aurora_i18n::tr!("outfit-studio-look-rename"), !view.busy) {
        st.looks.ask = Some(Ask::Rename(folder, name.to_string()));
    }
    let holds = !st.looks.contents.of(view.inv(), folder).is_empty();
    if menu::item_if(
        ui,
        p,
        "copy-filled",
        aurora_i18n::tr!("outfit-studio-look-duplicate"),
        !view.busy && holds,
    ) {
        duplicate(view, out, folder, name);
    }
    // the outfit worn now cannot go to the Trash (`appearance::category_plan`):
    // its Delete is left out, as in the Appearance window's outfit menu
    let removable = appearance::base(view.inv()) != Some(folder) && appearance::system_folder(view.inv(), FT_TRASH).is_some();
    if removable && menu::item_if(ui, p, "trash-filled", aurora_i18n::tr!("outfit-studio-look-delete"), !view.busy) {
        st.looks.ask = Some(Ask::Delete(folder));
    }
}

/// A new look holding what `folder` holds, named "<name> copy": its
/// clothing keeps its layer order.
fn duplicate(view: &View, out: &mut Out, folder: Uuid, name: &str) {
    let items = look_model::layered_contents(view.inv(), folder);
    let name = look_model::copy_name(name, |n| aurora_i18n::tr!("outfit-studio-look-copy-name", name = n.to_string()));
    out.message = Some((aurora_i18n::tr!("outfit-studio-msg-saving", name = name.clone()), false));
    out.requests.push(Request::Plain(Action::SaveStaged { name, items, over: None }));
}

/// A look opened over the wardrobe, like a place opened over the board:
/// its name, its picture large with its two ways of wearing it beside it,
/// and every wearable of it as a large card, worn, dragged, taken out or
/// managed on its own; what is let go of on it goes in it (`look_edit`).
fn open_look(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, folder: Uuid) {
    let area = ui.available_rect_before_wrap();
    let name = view.name(folder);
    let items: Vec<Uuid> = st.looks.contents.of(view.inv(), folder).to_vec();
    // worn only when the outfit is this look, as on its card
    let worn = st.looks.worn.look() == Some(folder);
    let edit = super::look_edit::Editing::of(view, folder, &items);
    ui.horizontal(|ui| {
        if widgets::icon_button(ui, p, "arrow-left", aurora_i18n::tr!("outfit-studio-look-back"), true) {
            st.looks.open = None;
        }
        let width = (ui.available_width() - 30.0).max(40.0);
        ui.add(widgets::elided_label(
            ui,
            RichText::new(&name).size(14.0).strong().color(p.ink),
            width,
        ))
        .on_hover_text(&name);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::icon_menu(ui, p, "dots-filled", aurora_i18n::tr!("outfit-studio-look-more"), |ui| {
                look_menu(ui, p, view, st, out, folder, &name, false);
            });
        });
    });
    ui.add_space(6.0);
    let art = look_art(st, view, p, folder);
    // the picture takes a good third of the wardrobe, the buttons the rest
    let side = (ui.available_width() * 0.38).clamp(96.0, 168.0).floor();
    ui.horizontal_top(|ui| {
        let (pic, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let radius = ui.visuals().window_corner_radius;
        ui.painter().rect_filled(pic, radius, p.field);
        paint_art(ui, p, pic, &art, &name, radius);
        if worn {
            worn_bar(ui, p, pic, radius);
            worn_chip(ui, p, pic, pic.width() - 2.0 * CHIP_MARGIN);
        }
        ui.vertical(|ui| {
            let mut line = aurora_i18n::tr!("outfit-studio-look-count", count = items.len());
            if worn {
                line = format!("{line} · {}", aurora_i18n::tr!("outfit-studio-look-all-worn"));
            }
            ui.add(egui::Label::new(RichText::new(line).size(11.5).color(p.muted)).wrap());
            ui.add_space(2.0);
            let size = Vec2::new(ui.available_width(), 30.0);
            if widgets::action_button(
                ui,
                p,
                "shirt-filled",
                aurora_i18n::tr!("outfit-studio-look-wear"),
                widgets::ActionKind::Primary,
                size,
            )
            .clicked()
            {
                act(view, out, Carried::Look(folder), Some(Spot::Place(Place::Top)), false);
            }
            if widgets::action_button(
                ui,
                p,
                "Inv_BodyShape",
                aurora_i18n::tr!("outfit-studio-look-body"),
                widgets::ActionKind::Flat,
                size,
            )
            .clicked()
            {
                act(view, out, Carried::Look(folder), Some(Spot::Place(Place::Body)), false);
            }
        });
    });
    ui.add_space(8.0);
    super::look_edit::hint(ui, p, &edit);
    if items.is_empty() {
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-look-empty")).color(p.muted));
    } else {
        cards(ui, "outfit_studio_open_look", items.len(), |ui, rect, index| {
            look_item_card(ui, p, view, st, out, rect, items[index], &edit);
        });
    }
    super::look_edit::drop_zone(ui, p, view, out, &edit, area);
}

/// A wearable of an opened look as a large card: its picture edge to edge,
/// the place it goes on, the worn mark and the favourite's star, its name.
/// A click wears only this piece on its place (Shift keeps what the place
/// holds), a drag carries it, a right click gives the item's menu, and the
/// pointer resting on it shows its preview and the button that takes it
/// out of the look, in the worn check's corner (`look_edit`).
#[allow(clippy::too_many_arguments)]
fn look_item_card(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    rect: Rect,
    id: Uuid,
    edit: &super::look_edit::Editing,
) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_look_item", id)), Sense::click_and_drag());
    // the card stays lit while the pointer is on its button
    let take_out = super::look_edit::pointer_on(ui, rect);
    let lit = resp.hovered() || take_out;
    let worn = view.worn_set.contains(&id);
    let picture = item_picture(st, view, id);
    let name = view.name(id);
    let spot = view.spot(id);
    let pic = card_face(ui, p, rect, lit);
    match picture {
        Some(texture) => cover(ui, pic, texture, top_corners(ui)),
        None => {
            super::placeholder::paint(ui, p, pic, &name, view.glyph(id, p));
        }
    }
    if let Some(spot) = &spot {
        // the chip at the picture's foot carries the extra icon itself
        let icon = if view.data.extra_icons.on_pictures {
            super::extra_icons::piece(view, id)
        } else {
            spot_icon(spot)
        };
        chip(
            ui,
            p,
            pos2(pic.left() + CHIP_MARGIN, pic.bottom() - CHIP_MARGIN - CHIP),
            pic.width() - 2.0 * CHIP_MARGIN,
            icon,
            &view.spot_label(spot),
            false,
        );
    }
    card_name(ui, p, rect, pic, &name);
    // the wardrobe's marks: worn, the accent at the picture's foot and a
    // round check at its top right; the badges at its top left
    let side = badge_side(rect.width());
    let inset = 5.0 + side / 2.0;
    if worn {
        worn_bar(ui, p, pic, egui::CornerRadius::ZERO);
    }
    if worn && !take_out {
        let center = pos2(pic.right() - inset, pic.top() + inset);
        ui.painter().circle_filled(center, side / 2.0 + 1.5, p.panel);
        ui.painter().circle_filled(center, side / 2.0, p.violet);
        paint_glyph(ui, "check", Rect::from_center_size(center, Vec2::splat(side * 0.66)), p.on_accent);
    }
    // HUD, alpha, versions, favourite and rights, as on the wardrobe's cards
    super::cards::badges(ui, p, view, id, pic);
    card_edge(ui, p, rect, lit);
    if take_out {
        super::look_edit::take_out_button(ui, p, view, out, edit, id, pic);
    }
    let tip = if worn {
        aurora_i18n::tr!("outfit-studio-worn-tip")
    } else {
        super::clash::card_tip(view)
    };
    let resp = preview::item_tooltip(resp, p, view, st, id, tip);
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Item(id),
                from_board: false,
            },
        );
    }
    if resp.clicked()
        && !worn
        && let Some(spot) = spot
    {
        let add = ui.input(|i| i.modifiers.shift);
        act(view, out, Carried::Item(id), Some(spot), add);
    }
    item_menu(&resp, p, view, st, out, id);
}

/// What the picture square of a look shows.
enum Art<'a> {
    /// The look's own picture.
    Picture(&'a egui::TextureHandle),
    /// Up to four of its pieces (`look_model::mosaic`).
    Mosaic(Vec<Piece<'a>>),
    /// The look's placeholder: no piece of it has a picture.
    Empty,
}

/// A piece of a look's mosaic: its picture, else its name and icon for
/// its placeholder.
struct Piece<'a> {
    picture: Option<&'a egui::TextureHandle>,
    name: String,
    glyph: (&'static str, egui::Color32),
}

/// What a look's picture square shows: the picture saved with the look,
/// else the pictures of its pieces, else its placeholder. A picture still
/// loading is asked for, and the mosaic shows meanwhile.
fn look_art<'a>(st: &mut State, view: &View<'a>, p: &Palette, folder: Uuid) -> Art<'a> {
    if let Some(texture) = look_picture(st, view, folder) {
        return Art::Picture(texture);
    }
    let pieces: Vec<Piece<'a>> = mosaic_of(st, view, folder)
        .into_iter()
        .map(|id| {
            let picture = item_picture(st, view, id);
            Piece {
                picture,
                // the name is only drawn by a placeholder
                name: if picture.is_none() { view.name(id) } else { String::new() },
                glyph: view.glyph(id, p),
            }
        })
        .collect();
    if pieces.is_empty() { Art::Empty } else { Art::Mosaic(pieces) }
}

/// The pieces the card of a look without a picture shows, chosen again when
/// the inventory changes and at least every `MOSAIC_FRESH`. A piece has a
/// picture when the Studio has one for it: taken here, its inventory
/// picture or its product's (`item_picture`).
fn mosaic_of(st: &mut State, view: &View, folder: Uuid) -> Vec<Uuid> {
    let inv = view.inv();
    let now = Instant::now();
    if let Some((generation, at, ids)) = st.looks.mosaics.get(&folder)
        && *generation == inv.generation
        && now.duration_since(*at) < MOSAIC_FRESH
    {
        return ids.clone();
    }
    let contents = st.looks.contents.of(inv, folder).to_vec();
    let pictures = &mut st.pictures;
    let ids = look_model::mosaic(
        &contents,
        |id| view.pics.photos.contains_key(&id) || view.pics.on_disk.contains(&id) || pictures.of_item(inv, id, view.textures).is_some(),
        |id| look_model::mosaic_rank(mosaic_place(view, id)),
    );
    st.looks.mosaics.insert(folder, (inv.generation, now, ids.clone()));
    ids
}

/// The place a piece shows on, for its rank in a mosaic: a category with a
/// place of its own counts as an accessory.
fn mosaic_place(view: &View, id: Uuid) -> Option<Place> {
    match view.spot(id)? {
        Spot::Place(place) => Some(place),
        Spot::Own(_) => Some(Place::Accessories),
    }
}

/// A look's card: its face, its picture, how many pieces it holds, its
/// name and its worn mark (`WornMark`); `light`, from 0 to 1, how lit it is
/// under the pointer, and `pressed` while the pointer presses it.
#[allow(clippy::too_many_arguments)]
fn paint_look_card(ui: &egui::Ui, p: &Palette, rect: Rect, art: &Art, name: &str, count: usize, mark: WornMark, light: f32, pressed: bool) {
    let pic = card_face_at(ui, p, rect, light);
    paint_art(ui, p, pic, art, name, top_corners(ui));
    if count > 0 {
        chip(
            ui,
            p,
            pos2(pic.left() + CHIP_MARGIN, pic.bottom() - CHIP_MARGIN - CHIP),
            pic.width() - 2.0 * CHIP_MARGIN,
            "stack-2-filled",
            &aurora_i18n::tr!("outfit-studio-look-count", count = count),
            false,
        );
    }
    card_name(ui, p, rect, pic, name);
    match mark {
        WornMark::Wearing => {
            worn_bar(ui, p, pic, egui::CornerRadius::ZERO);
            worn_chip(ui, p, pic, pic.width() / 2.0);
        }
        WornMark::AllOn => all_on_badge(ui, p, pic),
        WornMark::None => {}
    }
    if pressed {
        ui.painter()
            .rect_filled(rect, ui.visuals().window_corner_radius, p.violet.gamma_multiply(PRESSED_WASH));
    }
    card_edge_at(ui, p, rect, light);
}

/// The quiet mark of a look whose pieces are all on among other clothes
/// (`WornMark::AllOn`): a round check at its picture's top left, in the
/// panel's colour, as the favourite's star on the wardrobe's cards.
fn all_on_badge(ui: &egui::Ui, p: &Palette, pic: Rect) {
    let side = badge_side(pic.width());
    let center = pic.min + Vec2::splat(5.0 + side / 2.0);
    ui.painter().circle_filled(center, side / 2.0 + 1.5, p.panel.gamma_multiply(0.9));
    paint_glyph(
        ui,
        "check",
        Rect::from_center_size(center, Vec2::splat(side * 0.66)),
        p.violet_light,
    );
}

/// The square of a card's picture: its whole width, at its top.
fn picture_square(rect: Rect) -> Rect {
    Rect::from_min_size(rect.min, Vec2::splat(rect.width()))
}

/// A card's face, lit under the pointer as the wardrobe's cards are;
/// returns its picture's square.
fn card_face(ui: &egui::Ui, p: &Palette, rect: Rect, lit: bool) -> Rect {
    card_face_at(ui, p, rect, if lit { 1.0 } else { 0.0 })
}

/// `card_face` part lit (`light` from 0 to 1), as a card lights and goes
/// out under the pointer.
fn card_face_at(ui: &egui::Ui, p: &Palette, rect: Rect, light: f32) -> Rect {
    let face = p.field.lerp_to_gamma(p.raised, light.clamp(0.0, 1.0));
    ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, face);
    picture_square(rect)
}

/// The light outline of a card under the pointer, over its picture, as on
/// the wardrobe's cards.
fn card_edge(ui: &egui::Ui, p: &Palette, rect: Rect, lit: bool) {
    card_edge_at(ui, p, rect, if lit { 1.0 } else { 0.0 });
}

/// `card_edge` part lit (`light` from 0 to 1).
fn card_edge_at(ui: &egui::Ui, p: &Palette, rect: Rect, light: f32) {
    if light > 0.0 {
        ui.painter().rect_stroke(
            rect,
            ui.visuals().window_corner_radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.55 * light.min(1.0))),
            egui::StrokeKind::Inside,
        );
    }
}

/// The corners of a picture edge to edge at a card's top: the card's own
/// at the top, square at the bottom where the name follows.
fn top_corners(ui: &egui::Ui) -> egui::CornerRadius {
    egui::CornerRadius {
        sw: 0,
        se: 0,
        ..ui.visuals().window_corner_radius
    }
}

/// Paints `art` over the square `rect`, its corners rounded as `corners`:
/// one picture, or the pieces in a 2×2 mosaic parted by thin gaps (a
/// piece alone fills the square), or the look's placeholder.
fn paint_art(ui: &egui::Ui, p: &Palette, rect: Rect, art: &Art, name: &str, corners: egui::CornerRadius) {
    let pieces = match art {
        Art::Picture(texture) => {
            cover(ui, rect, texture, corners);
            return;
        }
        Art::Empty => {
            super::placeholder::paint(ui, p, rect, name, ("Inv_LookFolderClosed", p.violet_light));
            return;
        }
        Art::Mosaic(pieces) => pieces,
    };
    if let [piece] = pieces.as_slice() {
        paint_piece(ui, p, rect, piece, corners);
        return;
    }
    // each cell keeps the outer corner it sits in; the far cells end on the
    // square's edges, so the mosaic covers it to the pixel
    let x = rect.left() + ((rect.width() - MOSAIC_GAP) / 2.0).round();
    let y = rect.top() + ((rect.height() - MOSAIC_GAP) / 2.0).round();
    let zero = egui::CornerRadius::ZERO;
    let cells = [
        (
            Rect::from_min_max(rect.min, pos2(x, y)),
            egui::CornerRadius { nw: corners.nw, ..zero },
        ),
        (
            Rect::from_min_max(pos2(x + MOSAIC_GAP, rect.top()), pos2(rect.right(), y)),
            egui::CornerRadius { ne: corners.ne, ..zero },
        ),
        (
            Rect::from_min_max(pos2(rect.left(), y + MOSAIC_GAP), pos2(x, rect.bottom())),
            egui::CornerRadius { sw: corners.sw, ..zero },
        ),
        (
            Rect::from_min_max(pos2(x + MOSAIC_GAP, y + MOSAIC_GAP), rect.max),
            egui::CornerRadius { se: corners.se, ..zero },
        ),
    ];
    for (i, (cell, round)) in cells.into_iter().enumerate() {
        match pieces.get(i) {
            Some(piece) => paint_piece(ui, p, cell, piece, round),
            // a look of two or three pieces
            None => {
                ui.painter().rect_filled(cell, round, p.panel);
            }
        }
    }
}

fn paint_piece(ui: &egui::Ui, p: &Palette, rect: Rect, piece: &Piece, corners: egui::CornerRadius) {
    match piece.picture {
        Some(texture) => cover(ui, rect, texture, corners),
        None => {
            super::placeholder::paint(ui, p, rect, &piece.name, piece.glyph);
        }
    }
}

/// `texture` over `rect` with its own colours, cut from its middle to the
/// rect's proportions, its corners rounded as `corners` (`paint_cover`
/// rounds all four as a button's).
fn cover(ui: &egui::Ui, rect: Rect, texture: &egui::TextureHandle, corners: egui::CornerRadius) {
    let [w, h] = texture.size();
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let (rw, rh) = (rect.width().max(1.0), rect.height().max(1.0));
    let uv = if w * rh > h * rw {
        let m = (1.0 - (h * rw / rh) / w) / 2.0;
        Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
    } else {
        let m = (1.0 - (w * rh / rw) / h) / 2.0;
        Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
    };
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(corners)
        .tint(widgets::PICTURE_TINT)
        .paint_at(ui, rect);
}

/// A card's name under its picture, on two lines at most, cut with an
/// ellipsis; placed as on the wardrobe's cards. A word wider than the line
/// is never split over the two ("LEDERJACK" over "E"): the name then keeps
/// one line, cut at its end.
fn card_name(ui: &egui::Ui, p: &Palette, rect: Rect, pic: Rect, name: &str) {
    let font = egui::FontId::proportional(NAME_SIZE);
    let line = (rect.width() - 2.0 * NAME_INSET).max(1.0);
    let split = name.split_whitespace().any(|word| {
        ui.painter()
            .layout_no_wrap(word.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
            > line
    });
    let mut job = egui::text::LayoutJob::simple(name.to_owned(), font, p.ink, line);
    job.wrap.max_rows = if split { 1 } else { 2 };
    job.wrap.overflow_character = Some('…');
    let painter = ui.painter_at(rect);
    let galley = painter.layout_job(job);
    painter.galley(pos2(rect.left() + NAME_INSET, pic.bottom() + NAME_PAD), galley, p.ink);
}

/// The accent along the foot of a worn picture, as under an active tab and
/// on the wardrobe's cards; `corners`, the picture's own, give the bar its
/// lower ones.
fn worn_bar(ui: &egui::Ui, p: &Palette, pic: Rect, corners: egui::CornerRadius) {
    let bar = Rect::from_min_max(pos2(pic.left(), pic.bottom() - WORN_BAR), pic.max);
    let lower = egui::CornerRadius { nw: 0, ne: 0, ..corners };
    ui.painter().rect_filled(bar, lower, p.violet);
}

/// The "Worn" chip of a look all worn, over its picture's top left corner,
/// in the accent: a look has no single piece to tick, so it says it.
fn worn_chip(ui: &egui::Ui, p: &Palette, pic: Rect, max_width: f32) {
    chip(
        ui,
        p,
        pic.min + Vec2::splat(CHIP_MARGIN),
        max_width,
        "check",
        aurora_i18n::tr!("outfit-studio-worn"),
        true,
    );
}

/// The side of a card's round badges (worn, favourite), as on the
/// wardrobe's cards: a little larger on the large cards.
fn badge_side(card: f32) -> f32 {
    (card * 0.16).clamp(16.0, 22.0)
}

/// A small chip over a picture, its top left corner at `at`: an icon and a
/// short text, cut to `max_width`; on the panel's colour so it reads over
/// any picture, or in the accent for a state (`accent`).
fn chip(ui: &egui::Ui, p: &Palette, at: egui::Pos2, max_width: f32, icon: &str, text: &str, accent: bool) {
    let (face, ink, tint) = if accent {
        (p.violet, p.on_accent, p.on_accent)
    } else {
        (p.panel.gamma_multiply(0.88), p.ink, p.violet_light)
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(11.0), ink);
    let width = (6.0 + 12.0 + 4.0 + galley.size().x + 7.0).min(max_width.max(CHIP));
    let rect = Rect::from_min_size(at, Vec2::new(width, CHIP));
    ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, face);
    paint_glyph(
        ui,
        icon,
        Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(12.0)),
        tint,
    );
    // a text longer than the chip is cut at its edge
    let clip = ui.painter_at(Rect::from_min_max(rect.min, pos2(rect.right() - 4.0, rect.bottom())));
    widgets::paint_row_text(&clip, galley, rect.left() + 22.0, rect.center().y, ink);
}

/// The dialog of the question asked about a look, drawn over the window.
/// It goes away by itself when the look is gone meanwhile; the worn items
/// are read only when an answer saves them.
pub(super) fn dialogs(ctx: &egui::Context, p: &Palette, world: &World, busy: bool, st: &mut State, out: &mut Out) {
    let Some(mut ask) = st.looks.ask.take() else {
        return;
    };
    let inv = &world.inventory;
    let folder = ask.folder();
    if !is_look(inv, folder) {
        return;
    }
    let name = inv.folders.get(&folder).map(|f| f.info.name.clone()).unwrap_or_default();
    // what the board shows is what a look saves
    let moving = st.moving.clone();
    let worn = || {
        let points = world.outfit_attachment_points();
        let worn = studio_inv::wearing(inv, &points, &moving);
        let pinned = studio_inv::pinned(inv, &worn);
        worn_items(&worn, &pinned)
    };
    let size = Vec2::new(0.0, 26.0);
    let mut close = false;
    let response = widgets::Modal::new(egui::Id::unique("outfit_studio_look_ask")).show(ctx, |ui| {
        ui.set_width(360.0);
        match &mut ask {
            Ask::Rename(_, text) => {
                title(ui, p, aurora_i18n::tr!("outfit-studio-look-rename-title"));
                widgets::restricted_text_field(ui, true, text, widgets::TextPolicy::Ascii, |b, _| {
                    egui::TextEdit::singleline(b)
                        .char_limit(model::MAX_NAME_CHARS)
                        .desired_width(f32::INFINITY)
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let new = text.trim().to_string();
                    let valid = !new.is_empty() && new != name && !busy;
                    if widgets::action_button_if(
                        ui,
                        p,
                        "pencil-filled",
                        aurora_i18n::tr!("outfit-studio-look-rename-do"),
                        widgets::ActionKind::Primary,
                        size,
                        valid,
                    )
                    .clicked()
                    {
                        out.message = Some((
                            aurora_i18n::tr!("outfit-studio-look-msg-renaming", old = name.clone(), name = new.clone()),
                            false,
                        ));
                        out.requests.push(Request::Plain(Action::Category(folder, Update::Rename(new))));
                        close = true;
                    }
                    close |= cancel(ui, p, size);
                });
            }
            Ask::Update(_) => {
                title(ui, p, aurora_i18n::tr!("outfit-studio-look-update-title"));
                body(ui, p, &aurora_i18n::tr!("outfit-studio-look-update-ask", name = name.clone()));
                ui.horizontal(|ui| {
                    if widgets::action_button_if(
                        ui,
                        p,
                        "device-floppy-filled",
                        aurora_i18n::tr!("outfit-studio-look-update-do"),
                        widgets::ActionKind::Primary,
                        size,
                        !busy,
                    )
                    .clicked()
                    {
                        save_over(out, folder, &name, worn());
                        close = true;
                    }
                    close |= cancel(ui, p, size);
                });
            }
            Ask::Delete(_) => {
                title(ui, p, aurora_i18n::tr!("outfit-studio-look-delete-title"));
                // a look saved by a viewer holds links only: its items stay
                let text = if look_model::only_links(inv, folder) {
                    aurora_i18n::tr!("outfit-studio-look-delete-ask", name = name.clone())
                } else {
                    aurora_i18n::tr!("outfit-studio-look-delete-ask-own", name = name.clone())
                };
                body(ui, p, &text);
                ui.horizontal(|ui| {
                    if widgets::action_button_if(
                        ui,
                        p,
                        "trash-filled",
                        aurora_i18n::tr!("outfit-studio-look-delete-do"),
                        widgets::ActionKind::Danger,
                        size,
                        !busy,
                    )
                    .clicked()
                    {
                        match appearance::system_folder(inv, FT_TRASH) {
                            Some(trash) => {
                                out.message = Some((aurora_i18n::tr!("outfit-studio-look-msg-trashing", name = name.clone()), false));
                                out.requests.push(Request::Plain(Action::Category(folder, Update::Trash(trash))));
                            }
                            None => {
                                out.message = Some((
                                    aurora_i18n::tr!("world-appearance-the-trash-folder-is-unavailable").to_string(),
                                    true,
                                ));
                            }
                        }
                        close = true;
                    }
                    close |= cancel(ui, p, size);
                });
            }
            Ask::SameName(_, wanted) => {
                title(ui, p, aurora_i18n::tr!("outfit-studio-look-same-title"));
                body(ui, p, &aurora_i18n::tr!("outfit-studio-look-same-name", name = wanted.clone()));
                ui.horizontal(|ui| {
                    if widgets::action_button_if(
                        ui,
                        p,
                        "replace-filled",
                        aurora_i18n::tr!("outfit-studio-look-replace-do"),
                        widgets::ActionKind::Primary,
                        size,
                        !busy,
                    )
                    .clicked()
                    {
                        save_over(out, folder, &name, worn());
                        st.save_name.clear();
                        close = true;
                    }
                    if widgets::action_button_if(
                        ui,
                        p,
                        "device-floppy-filled",
                        aurora_i18n::tr!("outfit-studio-look-save-new"),
                        widgets::ActionKind::Flat,
                        size,
                        !busy,
                    )
                    .clicked()
                    {
                        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-saving", name = wanted.clone()), false));
                        out.requests.push(Request::Plain(Action::SaveStaged {
                            name: wanted.clone(),
                            items: worn(),
                            over: None,
                        }));
                        st.save_name.clear();
                        close = true;
                    }
                    close |= cancel(ui, p, size);
                });
            }
        }
    });
    if !close && !response.should_close() {
        st.looks.ask = Some(ask);
    }
}

/// The look's links replaced by `items` (`staged_save` with `over`): the
/// items themselves stay where they are in the inventory.
fn save_over(out: &mut Out, folder: Uuid, name: &str, items: Vec<Uuid>) {
    out.message = Some((aurora_i18n::tr!("outfit-studio-look-msg-updating", name = name.to_string()), false));
    out.requests.push(Request::Plain(Action::SaveStaged {
        name: name.to_string(),
        items,
        over: Some(folder),
    }));
}

fn title(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(17.0).color(p.ink));
    ui.add_space(8.0);
}

fn body(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).color(p.ink));
    ui.add_space(8.0);
}

fn cancel(ui: &mut egui::Ui, p: &Palette, size: Vec2) -> bool {
    widgets::action_button(ui, p, "x", aurora_i18n::tr!("common-cancel"), widgets::ActionKind::Flat, size).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::outfit_studio::CardSize;

    const NAME: f32 = 40.0;

    fn filled(lay: &Layout) -> f32 {
        lay.columns as f32 * lay.card + (lay.columns as f32 - 1.0) * CARD_GAP
    }

    #[test]
    fn the_look_cards_fill_the_row_to_its_edge() {
        for width in [140.0, 300.0, 360.0, 470.0, 520.0, 900.0] {
            let lay = layout(width, f32::INFINITY, 10.0, 30, CardSize::Medium, NAME);
            assert_eq!(lay.width, width, "no bar in an endless room");
            assert!((filled(&lay) - width).abs() < 1e-3, "{width}: {lay:?}");
            assert!(
                lay.card >= LOOK_CARD * 0.7 || lay.columns == 1,
                "never much smaller than the card it aims at: {lay:?}"
            );
        }
    }

    #[test]
    fn the_wardrobe_shows_two_or_three_looks_a_row() {
        assert_eq!(
            layout(360.0, f32::INFINITY, 10.0, 9, CardSize::Medium, NAME).columns,
            2,
            "the Studio's usual wardrobe"
        );
        assert_eq!(
            layout(300.0, f32::INFINITY, 10.0, 9, CardSize::Medium, NAME).columns,
            2,
            "the narrowest wardrobe keeps two looks a row"
        );
        assert_eq!(layout(470.0, f32::INFINITY, 10.0, 9, CardSize::Medium, NAME).columns, 3);
        assert_eq!(
            layout(100.0, f32::INFINITY, 10.0, 9, CardSize::Medium, NAME).columns,
            1,
            "a narrow room keeps one column"
        );
        assert_eq!(layout(0.0, f32::INFINITY, 10.0, 9, CardSize::Medium, NAME).columns, 1, "never none");
    }

    #[test]
    fn the_bar_s_strip_is_given_up_only_when_the_looks_scroll() {
        let few = layout(360.0, 600.0, 10.0, 2, CardSize::Medium, NAME);
        assert_eq!((few.width, few.columns, few.rows), (360.0, 2, 1));
        let many = layout(360.0, 600.0, 10.0, 20, CardSize::Medium, NAME);
        assert_eq!(many.width, 350.0);
        assert!((filled(&many) - 350.0).abs() < 1e-3);
        assert_eq!((many.columns, many.rows), (2, 10));
        assert_eq!(layout(360.0, 600.0, 10.0, 0, CardSize::Medium, NAME).rows, 0, "no look, no row");
    }

    #[test]
    fn every_card_size_shows_a_different_row_of_looks() {
        for width in [300.0, 360.0, 470.0, 520.0] {
            let [small, medium, large] = CardSize::ALL.map(|size| look_columns(width, size));
            assert!(small > medium, "{width}: {small} {medium}");
            assert!(medium > large || large == 1, "{width}: {medium} {large}");
            for size in CardSize::ALL {
                let lay = layout(width, f32::INFINITY, 10.0, 30, size, NAME);
                assert!((filled(&lay) - width).abs() < 1e-3, "{size:?} at {width}: {lay:?}");
            }
        }
        assert_eq!(look_columns(360.0, CardSize::Small), 3);
        assert_eq!(look_columns(360.0, CardSize::Large), 1, "one large picture a row");
        assert_eq!(look_columns(470.0, CardSize::Small), 4);
        assert_eq!(look_columns(470.0, CardSize::Large), 2);
        assert!(CardSize::ALL.iter().all(|size| look_columns(0.0, *size) >= 1), "never none");
    }
}
