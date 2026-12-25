//! The base outfits of the Body place (`world::outfit_studio::bases`): a
//! small button at the right end of the Body tile's header names the base
//! worn now and opens the list of bases, each with its picture, its name,
//! how many body pieces it holds and the AO set it brings along. A click
//! switches to it in one change, which the history keeps for Undo, and
//! plays its AO set. A look becomes a base from its menu ("Use as a base",
//! `look_menu_rows`), where its AO set is chosen too. Aurora's own.

use super::*;
use std::time::{Duration, Instant};

/// How long a switch asked for while a wear is on its way waits for it;
/// older, it is dropped rather than change the avatar long after the click.
const QUEUE_FOR: Duration = Duration::from_secs(20);
/// The widest the button grows in the header; a longer name is cut.
const BUTTON_MAX: f32 = 170.0;
/// The button's icon and caret, and its margins.
const ICON: f32 = 13.0;
const CARET: f32 = 10.0;
const INSET: f32 = 5.0;
/// The list's width, the side of a base's picture in it, a row's height,
/// and the list's height before it scrolls.
const LIST_WIDTH: f32 = 290.0;
const PICTURE: f32 = 44.0;
const ROW_HEIGHT: f32 = PICTURE + 8.0;
const LIST_HEIGHT: f32 = 380.0;
/// Between a row's edge and its picture, and its picture and its text.
const PAD: f32 = 6.0;

/// The picker's state: the bases as last listed, and a switch waiting for
/// the wear on its way.
#[derive(Default)]
pub(super) struct Picker {
    listed: Option<(Key, Arc<Vec<Entry>>)>,
    queued: Option<(Uuid, Instant)>,
}

/// What the list was built for: it is built again when the inventory, the
/// Studio's data or the worn outfit changes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    generation: u64,
    revision: u64,
    outfit: u64,
}

/// A base as the list shows it.
struct Entry {
    look: Uuid,
    name: String,
    /// Every wearable of its look, for what another base brought
    /// (`model::bases::switch`).
    items: Vec<Uuid>,
    /// Its pieces on the Body place (`model::bases::pieces`).
    pieces: Vec<Uuid>,
    /// It is the base worn now (`model::bases::worn_base`).
    worn: bool,
    /// The piece whose picture stands for the base when its look has no
    /// picture of its own: its head, else its body, else its first piece.
    face: Option<Uuid>,
    /// The AO set it brings along, by name.
    ao: Option<String>,
}

/// The bases, by name, listed again only when something they read changed:
/// the button reads them every frame.
fn entries(view: &View, st: &mut State) -> Arc<Vec<Entry>> {
    let key = Key {
        generation: view.inv().generation,
        revision: view.world.outfit_studio.revision(),
        outfit: view.outfit.changes(),
    };
    if let Some((built, list)) = &st.bases.listed
        && *built == key
    {
        return Arc::clone(list);
    }
    let list = Arc::new(list_bases(view));
    st.bases.listed = Some((key, Arc::clone(&list)));
    list
}

/// The looks of My Outfits marked as bases, by name (`looks`): a mark
/// whose look was deleted or moved out of My Outfits is left out.
fn list_bases(view: &View) -> Vec<Entry> {
    if view.data.bases.is_empty() {
        return Vec::new();
    }
    let point = |id: Uuid| view.points.get(&id).copied();
    let mut list: Vec<Entry> = super::looks(view.inv())
        .into_iter()
        .filter(|(look, _)| view.data.is_base(*look))
        .map(|(look, name)| {
            let items = studio_inv::outfit_contents(view.inv(), look);
            let pieces = model::bases::pieces(view.data, &items, |id| view.info(id), point);
            let sorted = model::base::base(view.data, &pieces, |id| view.info(id), point);
            let face = sorted.head.or(sorted.body).or(pieces.first().copied());
            Entry {
                look,
                name,
                items,
                pieces,
                worn: false,
                face,
                ao: view.data.base_ao(look).map(str::to_owned),
            }
        })
        .collect();
    let worn = model::bases::worn_base(list.iter().map(|e| (e.look, e.pieces.as_slice())), view.worn_set);
    for entry in &mut list {
        entry.worn = Some(entry.look) == worn;
    }
    list
}

/// The button of the Body tile's header, drawn in `ui` from its right end:
/// the base worn now (or "Bases") with a caret, the icon alone in a narrow
/// header. It opens the list of bases (`list_ui`). Also wears the switch
/// asked for during the last wear, once that is done.
pub(super) fn picker_button(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    if let Some((look, at)) = st.bases.queued {
        if at.elapsed() > QUEUE_FOR {
            st.bases.queued = None;
        } else if !view.busy {
            st.bases.queued = None;
            switch(view, st, out, look);
        }
    }
    let list = entries(view, st);
    let worn = list.iter().find(|e| e.worn);
    let room = ui.available_width().min(BUTTON_MAX);
    let height = ui.available_height().clamp(16.0, 20.0);
    let bare = INSET + ICON + INSET;
    if room < bare {
        return;
    }
    let label = worn.map_or_else(|| aurora_i18n::tr!("outfit-studio-bases").to_string(), |e| e.name.clone());
    // the name and its caret once a few letters of it fit
    let chrome = INSET + ICON + 4.0 + 4.0 + CARET + INSET;
    let galley = (room - chrome >= 24.0).then(|| widgets::elided_galley(ui, RichText::new(&label).size(11.5).color(p.ink), room - chrome));
    let width = galley.as_ref().map_or(bare, |g| chrome + g.size().x).ceil();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let resp = ui
        .interact(rect, egui::Id::unique("outfit_studio_bases"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let painter = ui.painter_at(rect);
    let face = if resp.hovered() || open { p.raised } else { p.panel };
    painter.rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, face);
    let mid = rect.center().y;
    let tint = if worn.is_some() { p.violet_light } else { p.muted };
    paint_glyph(
        ui,
        "man-filled",
        Rect::from_center_size(pos2(rect.left() + INSET + ICON / 2.0, mid), Vec2::splat(ICON)),
        tint,
    );
    if let Some(galley) = galley {
        widgets::paint_row_text(&painter, galley, rect.left() + INSET + ICON + 4.0, mid, p.ink);
        paint_glyph(
            ui,
            "caret-down-filled",
            Rect::from_center_size(pos2(rect.right() - INSET - CARET / 2.0, mid), Vec2::splat(CARET)),
            p.muted,
        );
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let tip = match worn {
        Some(e) => format!(
            "{}\n{}",
            aurora_i18n::tr!("outfit-studio-bases-current", name = e.name.as_str()),
            aurora_i18n::tr!("outfit-studio-bases-tip")
        ),
        None => aurora_i18n::tr!("outfit-studio-bases-tip").to_string(),
    };
    let resp = resp.on_hover_text(tip);
    // open until a base is picked or a click lands outside: the list's
    // scroll bar and a greyed row leave it up
    menu::dropdown(&resp, p, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        list_ui(ui, p, view, st, out, &list);
    });
}

/// The list of bases under the button: a row each, a click switching to
/// it; with none marked yet, how to mark one.
fn list_ui(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, list: &[Entry]) {
    menu::fixed_width(ui, LIST_WIDTH, |ui| {
        menu::section(ui, p, aurora_i18n::tr!("outfit-studio-bases-title"));
        if list.is_empty() {
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(aurora_i18n::tr!("outfit-studio-bases-none"))
                            .size(11.5)
                            .color(p.muted),
                    )
                    .wrap(),
                );
            });
            return;
        }
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("outfit_studio_bases_list")
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                for entry in list {
                    if row(ui, p, view, st, entry).clicked() {
                        switch(view, st, out, entry.look);
                        ui.close();
                    }
                }
            });
    });
}

/// One base of the list: its picture, its name, how many body pieces it
/// holds and its AO set; the worn one with the accent along its picture's
/// foot and a "Worn" pill, as a worn card. A look without body pieces is
/// shown greyed, with why in its tooltip.
fn row(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, entry: &Entry) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let usable = !entry.pieces.is_empty();
    let sense = if usable { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_base_row", entry.look)), sense);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let radius = ui.visuals().window_corner_radius;
    if usable && resp.hovered() {
        // as a hovered menu entry
        ui.painter().rect_filled(rect, radius, p.violet.gamma_multiply(0.35));
    }
    let pic = Rect::from_min_size(pos2(rect.left() + PAD, rect.center().y - PICTURE / 2.0), Vec2::splat(PICTURE));
    ui.painter().rect_filled(pic, ui.visuals().widgets.inactive.corner_radius, p.field);
    match base_picture(st, view, entry) {
        Some(texture) => paint_cover(ui, pic, texture),
        None => super::placeholder::paint(ui, p, pic, &entry.name, ("Inv_BodyShape", p.violet_light)),
    }
    let mut right = rect.right() - PAD - 2.0;
    if entry.worn {
        let bar = Rect::from_min_max(pos2(pic.left(), pic.bottom() - 3.0), pic.max);
        ui.painter().rect_filled(bar, 0.0, p.violet);
        let galley = ui.painter().layout_no_wrap(
            aurora_i18n::tr!("outfit-studio-worn").to_owned(),
            egui::FontId::proportional(10.5),
            p.on_accent,
        );
        let pill = Rect::from_min_size(
            pos2(right - galley.size().x - 12.0, rect.center().y - 9.0),
            Vec2::new(galley.size().x + 12.0, 18.0),
        );
        ui.painter().rect_filled(pill, radius, p.violet);
        widgets::paint_ink_centered(ui.painter(), galley, pill.center(), p.on_accent);
        right = pill.left() - PAD;
    }
    let left = pic.right() + PAD + 2.0;
    let name_font = egui::FontId::proportional(12.5);
    let detail_font = egui::FontId::proportional(11.0);
    let gap = widgets::two_lines_gap(ui, &name_font, &detail_font, 17.0);
    let mid = rect.center().y;
    let ink = if usable { p.ink } else { p.muted };
    let cut = widgets::paint_elided(ui, &entry.name, pos2(left, mid - gap / 2.0), right - left, name_font, ink);
    let mut detail = if usable {
        aurora_i18n::tr!("outfit-studio-bases-pieces", count = entry.pieces.len())
    } else {
        aurora_i18n::tr!("outfit-studio-bases-no-pieces").to_string()
    };
    if let Some(ao) = &entry.ao {
        detail = format!("{detail} · {}", aurora_i18n::tr!("outfit-studio-bases-ao", name = ao.as_str()));
    }
    widgets::paint_elided(ui, &detail, pos2(left, mid + gap / 2.0), right - left, detail_font, p.muted);
    let tip = if !usable {
        aurora_i18n::tr!("outfit-studio-bases-no-pieces-tip")
    } else if entry.worn {
        aurora_i18n::tr!("outfit-studio-bases-worn-tip")
    } else {
        aurora_i18n::tr!("outfit-studio-bases-switch-tip")
    };
    let tip = if cut { format!("{}\n{tip}", entry.name) } else { tip.to_string() };
    resp.on_hover_text(tip)
}

/// The picture of a base: the one saved with its look, else its head's or
/// its body's, which tell a base from another better than the look's main
/// piece (`look_picture`), the last resort.
fn base_picture<'a>(st: &mut State, view: &View<'a>, entry: &Entry) -> Option<&'a egui::TextureHandle> {
    let own = view.inv().folders.get(&entry.look).is_some_and(|f| !f.info.thumbnail.is_nil());
    if !own && let Some(texture) = entry.face.and_then(|id| item_picture(st, view, id)) {
        return Some(texture);
    }
    look_picture(st, view, entry.look)
}

/// Switches to the base `look`, as one change of the board that the
/// history keeps (`model::bases::switch`), and plays its AO set; says what
/// changed, or why nothing did. Waits for a wear on its way.
fn switch(view: &View, st: &mut State, out: &mut Out, look: Uuid) {
    let name = view.name(look);
    if view.busy {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-queued", name = name.as_str()), false));
        st.bases.queued = Some((look, Instant::now()));
        return;
    }
    let list = entries(view, st);
    let Some(entry) = list.iter().find(|e| e.look == look) else {
        return;
    };
    if entry.pieces.is_empty() {
        out.message = Some((aurora_i18n::tr!("outfit-studio-bases-no-pieces-tip").to_string(), true));
        return;
    }
    let others: Vec<Uuid> = list
        .iter()
        .filter(|e| e.look != look)
        .flat_map(|e| e.items.iter().copied())
        .collect();
    let mut change = match model::bases::switch(&view.worn_board(), &entry.items, &others) {
        Ok(change) => change,
        Err(refusal) => {
            out.message = Some((refusal_text(&name, refusal), true));
            return;
        }
    };
    along::complete(view, &mut change, &entry.items);
    out.edits.extend(along::put_on(view, &change, &entry.items));
    let mut parts: Vec<String> = Vec::new();
    let mut warn = false;
    if let Some(action) = studio_inv::board_action(&change) {
        parts.push(change_text(view, &change, &name, false));
        out.requests.push(Request::Change {
            action,
            label: name.clone(),
        });
    }
    if let Some(ao) = &entry.ao {
        if st.ao_sets.iter().any(|set| set == ao) {
            out.requests.push(Request::AoSet(ao.clone()));
            parts.push(aurora_i18n::tr!("outfit-studio-msg-base-ao", name = ao.as_str()));
        } else {
            parts.push(aurora_i18n::tr!("outfit-studio-msg-base-ao-missing", name = ao.as_str()));
            warn = true;
        }
    }
    if parts.is_empty() {
        parts.push(aurora_i18n::tr!("outfit-studio-msg-already-on", name = name.as_str()));
    }
    out.message = Some((parts.join(" "), warn));
}

/// The rows of a look's menu (`looks::look_menu`) that make it a base or
/// no longer, and, for a base, choose the AO set it brings along among the
/// AO window's sets.
pub(super) fn look_menu_rows(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, look: Uuid) {
    let on = view.data.is_base(look);
    if menu::check(ui, p, "man-filled", aurora_i18n::tr!("outfit-studio-base-use"), on, true) {
        out.edits.push(Edit::Base(look, !on));
        let name = view.name(look);
        let text = if on {
            aurora_i18n::tr!("outfit-studio-msg-base-off", name = name.as_str())
        } else {
            aurora_i18n::tr!("outfit-studio-msg-base-on", name = name.as_str())
        };
        out.message = Some((text, false));
    }
    if !on || st.ao_sets.is_empty() {
        return;
    }
    let chosen = view.data.base_ao(look);
    let sets = &st.ao_sets;
    menu::submenu(ui, p, "walk", aurora_i18n::tr!("outfit-studio-base-ao"), true, |ui| {
        if menu::check(ui, p, "ban", aurora_i18n::tr!("outfit-studio-base-ao-none"), chosen.is_none(), true) {
            out.edits.push(Edit::BaseAo(look, None));
        }
        for set in sets {
            if menu::check(ui, p, "walk", set, chosen == Some(set.as_str()), true) {
                out.edits.push(Edit::BaseAo(look, Some(set.clone())));
            }
        }
    });
}
