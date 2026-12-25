//! The wardrobe's search and filters (Outfit Studio, Aurora's own): the
//! search field, the menu of the places and the user's categories, the card
//! size and the sort on one row; the quick filters on the next, with how
//! many items the wardrobe shows. Two rows whatever the number of
//! categories, so the cards start high in the column; a quick filter that
//! does not fit the width keeps its icon alone, its name in its tooltip.
//! The quick filters are a list (`quick_row`): a feature adds its own at
//! the list's end, and a piece added after them wraps to a line of its own
//! rather than being cut. The card size and the sort sit on faces of the
//! pills' height, so the first row reads as one strip of controls.

use super::filter::{Kind, LeftOut, Quick, Wear};
use super::*;

/// The side of a quick filter cut to its icon: `widgets::filter_pill`'s
/// 9-point margins around its 13-point icon.
const ICON_PILL: f32 = 9.0 + 13.0 + 9.0;
/// The built-in categories the places say too little of: a hat and a bag
/// are both accessories, a skin and a shape both the body.
const KINDS: [&str; 10] = [
    "head", "skin", "makeup", "tattoos", "hats", "ears", "gloves", "held", "weapons", "aos",
];
/// What the places pill holds after its name: the gap and the 12-point
/// chevron or cross, as `widgets::dot_pill`'s cross.
const TRAIL: f32 = 5.0 + 12.0;
/// The places pill names a long category by its first characters.
const LABEL_CHARS: usize = 16;
/// The gap between the quick filters, as tight as the pills of the other
/// lists.
const GAP: f32 = 4.0;
/// The places menu scrolls past this height (many categories).
const MENU_HEIGHT: f32 = 420.0;
/// The height of the pills (`widgets::filter_pill`), and the side of the
/// faces of the card size and the sort beside them.
const PILL: f32 = 26.0;
/// The gap between the pieces of the first row: a little wider than the
/// quick filters', the field and the pills being of different kinds.
pub(super) const ROW_GAP: f32 = 6.0;
/// The size of the count's text, as the footer's hint.
const COUNT_SIZE: f32 = 12.0;
/// The width and the glyph of what an empty list says.
const EMPTY_WIDTH: f32 = 300.0;
const EMPTY_GLYPH: f32 = 34.0;

/// The pill of a quick filter of the second row.
struct Pill {
    quick: Quick,
    icon: &'static str,
    label: &'static str,
    /// What its tooltip says besides its name.
    tip: Option<String>,
}

/// The search and filters over the wardrobe's cards.
pub(super) fn bar(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    search_row(ui, p, view, st, out);
    quick_row(ui, p, view, st);
}

/// The search field, then the places menu and the sort at the row's end.
fn search_row(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let data = view.data;
    let chosen = st.filter.kind.is_some();
    let (icon, label) = match &st.filter.kind {
        Some(kind) => kind_face(data, kind),
        None => ("layout-grid-filled", aurora_i18n::tr!("outfit-studio-filter-places").to_string()),
    };
    let label = short(&label, LABEL_CHARS);
    let mut pick = None;
    ui.horizontal(|ui| {
        // right to left: the sort ends the row, flush with the cards, and
        // the search takes the room the places pill and the sort leave
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = ROW_GAP;
            menu_face(ui, p, &mut |ui| {
                widgets::icon_menu(ui, p, "sort-ascending-2-filled", aurora_i18n::tr!("outfit-studio-sort"), |ui| {
                    let newest = data.view.newest_first;
                    let label = aurora_i18n::tr!("outfit-studio-sort-newest");
                    if menu::check(ui, p, "calendar-filled", label, newest, true) {
                        out.edits.push(Edit::NewestFirst);
                    }
                    for (sort, label) in [
                        (Sort::Name, aurora_i18n::tr!("outfit-studio-sort-name")),
                        (Sort::Kind, aurora_i18n::tr!("outfit-studio-sort-kind")),
                        (Sort::Point, aurora_i18n::tr!("outfit-studio-sort-point")),
                        (Sort::FavoritesFirst, aurora_i18n::tr!("outfit-studio-sort-favorites")),
                        (Sort::LastWorn, aurora_i18n::tr!("outfit-studio-sort-last-worn")),
                        (Sort::MostWorn, aurora_i18n::tr!("outfit-studio-sort-most-worn")),
                    ] {
                        if menu::check(ui, p, "sort-ascending-2-filled", label, !newest && data.view.sort == sort, true) {
                            out.edits.push(Edit::Sort(sort));
                        }
                    }
                });
            });
            menu_face(ui, p, &mut |ui| super::cards::card_size_menu(ui, p, view, out));
            let (resp, cleared) = places_pill(ui, p, icon, &label, chosen);
            if cleared {
                pick = Some(None);
            }
            menu::dropdown(&resp, p, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                places_menu(ui, p, data, st.filter.kind.as_ref(), &mut pick);
            });
            let width = ui.available_width();
            let search = widgets::search_field(ui, p, &mut st.search, aurora_i18n::tr!("outfit-studio-search-items"), width);
            keys::find(ui, p, &search, st.search.is_empty());
        });
    });
    if let Some(kind) = pick {
        st.filter.choose(kind);
    }
}

/// The icon and the name of a place or a category that filters the wardrobe.
fn kind_face(data: &Data, kind: &Kind) -> (&'static str, String) {
    match kind {
        Kind::Place(place) => (place_icon(*place), place_label(*place)),
        Kind::Category(c) => {
            let own = data.categories.iter().any(|own| own.id == *c);
            let icon = if own { "tag-filled" } else { super::categories::builtin_icon(c) };
            (icon, category_label(data, c))
        }
    }
}

/// The free room `rect` of a place of the look: a click shows in the
/// wardrobe what goes there, a second one every place again. Drawn before
/// the pictures and the buttons of the place, which keep their own clicks.
/// The place the wardrobe is filtered on has a thin line around `tile`.
pub(super) fn from_place(ui: &egui::Ui, p: &Palette, st: &mut State, spot: &Spot, rect: Rect, tile: Rect) {
    let kind = match spot {
        Spot::Place(place) => Kind::Place(*place),
        Spot::Own(id) => Kind::Category(id.clone()),
    };
    let on = st.tab == 0 && st.filter.kind.as_ref() == Some(&kind);
    if on {
        ui.painter().rect_stroke(
            tile,
            ui.visuals().window_corner_radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.45)),
            egui::StrokeKind::Inside,
        );
    }
    if egui::DragAndDrop::has_any_payload(ui.ctx()) {
        return;
    }
    let tip = if on {
        aurora_i18n::tr!("outfit-studio-filter-clear")
    } else {
        aurora_i18n::tr!("outfit-studio-find-for-place")
    };
    let clicked = ui
        .interact(rect, egui::Id::unique(("outfit_studio_find", spot)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text_at_pointer(tip)
        .clicked();
    if clicked {
        show_place(st, (!on).then_some(kind));
    }
}

/// The Items tab on what goes on a place, or on every place again. The
/// search and the other filters stay, narrowing it further; "Worn" alone is
/// let go of, which would leave only what the place holds already.
pub(super) fn show_place(st: &mut State, kind: Option<Kind>) {
    st.filter.choose(kind);
    if st.filter.worn == Some(Wear::Worn) {
        st.filter.worn = None;
    }
    st.tab = 0;
    st.inbox = super::inbox::Inbox::default();
}

/// A square face of the pills' height under a frameless menu button (the
/// sort, the card size), so it reads as a control of the row and not as a
/// loose glyph; it lights as a pill does under the pointer. The button
/// fills the face, so the whole square opens its menu.
pub(super) fn menu_face(ui: &mut egui::Ui, p: &Palette, body: &mut dyn FnMut(&mut egui::Ui)) {
    let layout = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
    ui.allocate_ui_with_layout(Vec2::splat(PILL), layout, |ui| {
        let rect = ui.max_rect();
        let fill = if ui.rect_contains_pointer(rect) { p.raised } else { p.bar };
        ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, fill);
        body(ui);
    });
}

/// The pill that opens the places menu: "Places" and a chevron while no
/// place or category filters the wardrobe; once one does, lit with its icon
/// and name, and a cross that shows every place again. Returns the pill and
/// whether its cross was clicked.
fn places_pill(ui: &mut egui::Ui, p: &Palette, icon: &str, label: &str, chosen: bool) -> (egui::Response, bool) {
    let width = widgets::filter_pill_width(ui, icon, label) + TRAIL;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, PILL), Sense::hover());
    let resp = widgets::filter_pill_at(ui, p, rect, egui::Id::unique("outfit_studio_places"), icon, label, chosen)
        .on_hover_text(aurora_i18n::tr!("outfit-studio-filter-places-tip"));
    let end = Rect::from_center_size(pos2(rect.right() - 9.0 - 6.0, rect.center().y), Vec2::splat(16.0));
    let glyph = Rect::from_center_size(end.center(), Vec2::splat(12.0));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if !chosen {
        if let Some(t) = icons::global("chevron-down") {
            ui.painter().image(t.id(), glyph, uv, p.muted);
        }
        return (resp, false);
    }
    // laid over the pill after it, so a click on the cross is the cross's alone
    let cross = ui.interact(end, egui::Id::unique("outfit_studio_places_clear"), Sense::click());
    let tint = if cross.hovered() { p.ink } else { p.muted };
    if let Some(t) = icons::global("x") {
        ui.painter().image(t.id(), glyph, uv, tint);
    }
    let cleared = cross
        .on_hover_text(aurora_i18n::tr!("outfit-studio-filter-clear"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();
    (resp, cleared)
}

/// Every place of the look, the kinds that share one in a menu of their
/// own, then the user's categories, each with its
/// icon: a click filters the wardrobe on it beside the quick filters, a
/// click on the checked one shows every place again. `pick` takes what was
/// chosen, none for every place.
fn places_menu(ui: &mut egui::Ui, p: &Palette, data: &Data, current: Option<&Kind>, pick: &mut Option<Option<Kind>>) {
    crate::ui::scroll_area::ScrollArea::vertical()
        .max_height(MENU_HEIGHT)
        .show(ui, |ui| {
            let any = current.is_none();
            if menu::check(
                ui,
                p,
                "layout-grid-filled",
                aurora_i18n::tr!("outfit-studio-filter-any-place"),
                any,
                true,
            ) && !any
            {
                *pick = Some(None);
            }
            menu::separator(ui, p);
            let mut row = |ui: &mut egui::Ui, kind: Kind| {
                let on = current == Some(&kind);
                let (icon, label) = kind_face(data, &kind);
                if menu::check(ui, p, icon, &label, on, true) {
                    *pick = Some((!on).then_some(kind));
                }
            };
            for place in Place::ALL {
                row(ui, Kind::Place(place));
            }
            // out of the way, but for the one that filters now
            if let Some(Kind::Category(id)) = current
                && KINDS.contains(&id.as_str())
            {
                row(ui, Kind::Category(id.clone()));
            }
            menu::submenu(ui, p, "dots", aurora_i18n::tr!("outfit-studio-filter-more-kinds"), true, |ui| {
                for id in KINDS {
                    row(ui, Kind::Category(id.to_owned()));
                }
            });
            if !data.categories.is_empty() {
                menu::separator(ui, p);
                menu::section(ui, p, aurora_i18n::tr!("outfit-studio-categories"));
                for c in &data.categories {
                    row(ui, Kind::Category(c.id.clone()));
                }
            }
        });
}

/// The quick filters, one click each, all that are lit narrowing the
/// wardrobe together, then how many items it shows. The count's number keeps its room before the filters take the
/// rest, so it never drops off a narrow column; a piece added after the
/// filters wraps to the next line when the row is full.
fn quick_row(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State) {
    let body = select::worn_body(view, st);
    let mut quick = vec![
        Pill {
            quick: Quick::All,
            icon: "stack-2-filled",
            label: aurora_i18n::tr!("outfit-studio-all"),
            tip: None,
        },
        Pill {
            quick: Quick::Favorites,
            icon: "star-filled",
            label: aurora_i18n::tr!("outfit-studio-favorites"),
            tip: None,
        },
        Pill {
            quick: Quick::Wear(Wear::Worn),
            icon: "check",
            label: aurora_i18n::tr!("outfit-studio-worn"),
            tip: None,
        },
        Pill {
            quick: Quick::Wear(Wear::Never),
            icon: "hanger-2-filled",
            label: aurora_i18n::tr!("outfit-studio-not-worn-yet"),
            tip: Some(aurora_i18n::tr!("outfit-studio-not-worn-yet-tip").to_string()),
        },
    ];
    if let Some(body) = body {
        quick.push(Pill {
            quick: Quick::Fits(body),
            icon: "body-scan",
            label: aurora_i18n::tr!("outfit-studio-fits-body"),
            tip: Some(aurora_i18n::tr!("outfit-studio-fits-body-tip", brand = body.name())),
        });
    }
    if let Some(tip) = super::furniture::pill_tip(st) {
        quick.push(Pill {
            quick: Quick::LeftOut(LeftOut::Furniture),
            icon: super::furniture::pill_icon(),
            label: aurora_i18n::tr!("outfit-studio-furniture"),
            tip: Some(tip),
        });
    }
    if let Some(tip) = super::unpack::pill_tip(st, view.data) {
        quick.push(Pill {
            quick: Quick::LeftOut(LeftOut::Unpackers),
            icon: super::unpack::pill_icon(),
            label: aurora_i18n::tr!("outfit-studio-unpack-filter"),
            tip: Some(tip),
        });
    }
    // the list is built after the bar: its length as last built, and
    // one more frame when the search or a filter just changed it
    let key = super::frame::list_key(view, st);
    let found = match &st.cache {
        Some((built, list)) => {
            if *built != key {
                ui.ctx().request_repaint();
            }
            list.len()
        }
        None => 0,
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let full: Vec<f32> = quick.iter().map(|q| widgets::filter_pill_width(ui, q.icon, q.label)).collect();
        let lit: Vec<bool> = quick.iter().map(|q| st.filter.on(q.quick)).collect();
        let kept = if found > 0 {
            text_width(ui, &found.to_string()) + 2.0 * GAP
        } else {
            0.0
        };
        // the inbox's pill ends the filters while pieces wait (`inbox`): they
        // leave it its room
        let inbox = super::inbox::pill(ui, view, st);
        let waiting = inbox.as_ref().map_or(0.0, |pill| pill.width() + GAP);
        let room = (ui.available_size_before_wrap().x - kept - waiting).max(0.0);
        let rare: Vec<bool> = quick.iter().map(|q| matches!(q.quick, Quick::LeftOut(_))).collect();
        let named = names_kept(&full, &lit, &rare, ICON_PILL, GAP, room);
        for (index, q) in quick.iter().enumerate() {
            let on = lit[index];
            let resp = if named[index] {
                widgets::filter_pill(ui, p, q.icon, q.label, on)
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ICON_PILL, PILL), Sense::hover());
                widgets::filter_pill_at(ui, p, rect, egui::Id::unique(("outfit_studio_quick", index)), q.icon, "", on)
            };
            let resp = match (&q.tip, named[index]) {
                (Some(tip), true) => resp.on_hover_text(tip.as_str()),
                (Some(tip), false) => resp.on_hover_text(format!("{}\n{tip}", q.label)),
                (None, true) => resp,
                (None, false) => resp.on_hover_text(q.label),
            };
            if resp.clicked() {
                st.filter.toggle(q.quick);
            }
        }
        if let Some(pill) = inbox {
            pill.show(ui, p, st);
        }
        if found > 0 {
            count(ui, p, found);
        }
    });
}

/// The wardrobe with nothing to show, in the middle of its column: what it
/// was asked for, and a button to let go of the search and one of the
/// filters, whichever leaves it empty.
pub(super) fn nothing_found(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State) {
    let typed = st.search.trim();
    let mut asked: Vec<String> = Vec::new();
    if !typed.is_empty() {
        asked.push(format!("“{}”", short(typed, LABEL_CHARS * 2)));
    }
    let filter = &st.filter;
    asked.extend(filter.kind.as_ref().map(|kind| kind_face(view.data, kind).1));
    let lit = [
        (filter.favorites, aurora_i18n::tr!("outfit-studio-favorites")),
        (filter.worn == Some(Wear::Worn), aurora_i18n::tr!("outfit-studio-worn")),
        (filter.worn == Some(Wear::Never), aurora_i18n::tr!("outfit-studio-not-worn-yet")),
        (filter.fits.is_some(), aurora_i18n::tr!("outfit-studio-fits-body")),
        (
            filter.left_out == Some(LeftOut::Furniture),
            aurora_i18n::tr!("outfit-studio-furniture"),
        ),
        (
            filter.left_out == Some(LeftOut::Unpackers),
            aurora_i18n::tr!("outfit-studio-unpack-filter"),
        ),
    ];
    asked.extend(lit.into_iter().filter(|(on, _)| *on).map(|(_, label)| label.to_owned()));
    let (searched, filtered) = (!typed.is_empty(), filter.any());
    let title = if searched || filtered {
        aurora_i18n::tr!("outfit-studio-no-items")
    } else {
        aurora_i18n::tr!("outfit-studio-no-items-at-all")
    };
    let (mut search, mut filters) = (false, false);
    empty_column(ui, p, "hanger-2-filled", title, &asked.join(" · "), &mut |ui| {
        let clear =
            |ui: &mut egui::Ui, label: &str| widgets::action_button(ui, p, "x", label, widgets::ActionKind::Flat, Vec2::ZERO).clicked();
        search = searched && clear(ui, aurora_i18n::tr!("outfit-studio-clear-search"));
        filters = filtered && clear(ui, aurora_i18n::tr!("outfit-studio-clear-filters"));
    });
    if search {
        st.search.clear();
    }
    if filters {
        st.filter = Filter::default();
    }
}

/// An empty list's column, in its middle a little below the top: a glyph,
/// what it is, a muted line under it and what helps on.
pub(super) fn empty_column(ui: &mut egui::Ui, p: &Palette, glyph: &str, title: &str, line: &str, foot: &mut dyn FnMut(&mut egui::Ui)) {
    let pane = ui.available_rect_before_wrap();
    let width = pane.width().min(EMPTY_WIDTH);
    let top = pane.top() + (pane.height() * 0.22).clamp(12.0, 120.0);
    let column = Rect::from_min_max(
        pos2(pane.center().x - width / 2.0, top),
        pos2(pane.center().x + width / 2.0, pane.bottom().max(top)),
    );
    let layout = egui::Layout::top_down(egui::Align::Center);
    ui.scope_builder(egui::UiBuilder::new().max_rect(column).layout(layout), |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(EMPTY_GLYPH), Sense::hover());
        paint_glyph(ui, glyph, rect, p.violet_light.gamma_multiply(0.8));
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(13.5).color(p.ink));
        if !line.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(line).size(COUNT_SIZE).color(p.muted));
        }
        ui.add_space(10.0);
        foot(ui);
    });
}

/// The width of `text` in the count's font.
fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::proportional(COUNT_SIZE), egui::Color32::PLACEHOLDER)
        .size()
        .x
}

/// How many items the wardrobe shows, at the row's end when there is room:
/// in words, else the bare number with the words in its tooltip.
fn count(ui: &mut egui::Ui, p: &Palette, found: usize) {
    let words = aurora_i18n::tr!("outfit-studio-found", count = found);
    let number = found.to_string();
    let room = ui.available_size_before_wrap().x - GAP;
    let (text, bare) = if text_width(ui, &words) <= room {
        (words.clone(), false)
    } else if text_width(ui, &number) <= room {
        (number, true)
    } else {
        return;
    };
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let resp = ui.label(RichText::new(text).size(COUNT_SIZE).color(p.muted));
        if bare {
            resp.on_hover_text(words);
        }
    });
}

/// Which quick filters keep their name within `room` points: all of them
/// when they fit; else they are cut to their icon one by one, the `rare`
/// ones first, then from the first of the row (the best known icons lead
/// it), a `lit` one after all the others: a second row would move every
/// card down whenever a filter with a long name is lit.
fn names_kept(full: &[f32], lit: &[bool], rare: &[bool], icon: f32, gap: f32, room: f32) -> Vec<bool> {
    let mut named = vec![true; full.len()];
    let mut width = full.iter().sum::<f32>() + gap * full.len().saturating_sub(1) as f32;
    let set = |list: &[bool], index: usize| list.get(index).copied().unwrap_or_default();
    let mut order: Vec<usize> = (0..full.len()).collect();
    order.sort_by_key(|index| (set(lit, *index), !set(rare, *index)));
    for index in order {
        if width <= room {
            break;
        }
        named[index] = false;
        width -= full[index] - icon;
    }
    named
}

/// `text` cut to `most` characters, an ellipsis ending what was cut.
fn short(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let cut: String = text.chars().take(most.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: [f32; 5] = [47.0, 82.0, 64.0, 97.0, 97.0];

    #[test]
    fn every_name_stays_when_the_row_fits() {
        // 387 points of pills and 4 gaps of 4
        assert_eq!(names_kept(&WIDTHS, &[false; 5], &[], 31.0, 4.0, 403.0), vec![true; 5]);
    }

    #[test]
    fn the_first_filters_lose_their_names_until_the_row_fits() {
        // 403 wide: All cut (-16) is 387, still over; Favorites cut (-51) is 336
        assert_eq!(
            names_kept(&WIDTHS, &[false; 5], &[], 31.0, 4.0, 360.0),
            vec![false, false, true, true, true]
        );
        assert_eq!(
            names_kept(&WIDTHS, &[false; 5], &[], 31.0, 4.0, 390.0),
            vec![false, true, true, true, true]
        );
    }

    #[test]
    fn a_lit_filter_keeps_its_name() {
        // All lit: Favorites goes instead, 403 - 51 is 352
        assert_eq!(
            names_kept(&WIDTHS, &[true, false, false, false, false], &[], 31.0, 4.0, 360.0),
            vec![true, false, true, true, true]
        );
        // four icons, the lit one's name and the gaps are 237
        let lit = [false, false, false, true, false];
        assert_eq!(names_kept(&WIDTHS, &lit, &[], 31.0, 4.0, 240.0), lit.to_vec());
        // narrower: its icon alone, lit, rather than a second row
        assert_eq!(names_kept(&WIDTHS, &lit, &[], 31.0, 4.0, 230.0), vec![false; 5]);
    }

    #[test]
    fn a_rare_filter_loses_its_name_first() {
        let rare = [false, false, false, false, true];
        // 403 - 66 is 337
        assert_eq!(
            names_kept(&WIDTHS, &[false; 5], &rare, 31.0, 4.0, 390.0),
            vec![true, true, true, true, false]
        );
        assert_eq!(
            names_kept(&WIDTHS, &[false; 5], &rare, 31.0, 4.0, 330.0),
            vec![false, true, true, true, false]
        );
    }

    #[test]
    fn no_filter_no_name() {
        assert!(names_kept(&[], &[], &[], 31.0, 4.0, 0.0).is_empty());
    }

    #[test]
    fn a_long_name_is_cut_with_an_ellipsis() {
        assert_eq!(short("Makeup", 16), "Makeup");
        assert_eq!(short("Sixteen chars ok", 16), "Sixteen chars ok");
        assert_eq!(short("Evening dresses for winter", 16), "Evening dresses…");
        // the cut never ends on a space before the ellipsis
        assert_eq!(short("Body (base) and more", 13), "Body (base)…");
        // characters, not bytes
        assert_eq!(short("ドレスとアクセサリーと靴", 5), "ドレスと…");
    }
}
