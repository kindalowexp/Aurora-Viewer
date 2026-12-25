//! The larger preview of an item that a wardrobe card or a picture on the
//! look shows when the pointer rests on it, after the usual tooltip delay,
//! in place of a plain name: what helps choose it. Its picture, the width
//! of the preview, with the cards' worn and favourite marks (`placeholder`
//! when it has none); its whole name, and the store it comes from when the
//! name says it plainly; then one line per fact, each with its icon: the
//! place of the look it shows on, whether it is worn now and where (or
//! the point it goes on), how often and how long ago it was worn, the
//! bodies it is made for set against the worn one, no copy; its
//! categories; last, how to use what the pointer is on.

use super::*;
use crate::world::outfit_studio::fit;

/// The side of the preview's picture, and the preview's width.
const PICTURE: f32 = 220.0;
/// The side of a fact's icon.
const ICON: f32 = 14.0;

/// The pairs of brackets a store's tag is written in at the start of a
/// name ("[Store] Dress", "【Store】 Dress").
const BRACKETS: [(char, char); 4] = [('[', ']'), ('{', '}'), ('«', '»'), ('【', '】')];

/// What a tag at the start of a name says when it names no store: what is
/// in the box, an offer, a kind of piece.
const NOT_STORES: &[&str] = &[
    "add",
    "alpha",
    "applier",
    "body",
    "bom",
    "box",
    "boxed",
    "color",
    "colour",
    "demo",
    "dress",
    "event",
    "exclusive",
    "eyes",
    "fatpack",
    "gift",
    "group gift",
    "hair",
    "head",
    "hud",
    "jewelry",
    "limited",
    "mesh",
    "new",
    "outfit",
    "rez",
    "sale",
    "shape",
    "shoes",
    "size",
    "skin",
    "skirt",
    "tattoo",
    "top",
    "unpack",
    "vip",
    "wear",
];

/// `resp` with the preview of the item `id` as its tooltip; `hint`, how to
/// use what the pointer is on, muted under it when not empty.
pub(super) fn item_tooltip(resp: egui::Response, p: &Palette, view: &View, st: &mut State, id: Uuid, hint: &str) -> egui::Response {
    // the middle of the look shows it big once the pointer rests on it
    st.spotlight.hover(&resp, id);
    resp.on_hover_ui(|ui| contents(ui, p, view, st, id, hint))
}

fn contents(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, id: Uuid, hint: &str) {
    // beside the middle of the look, which shows the piece big, words are
    // enough, and the cards around the pointer stay in sight
    let pictured = !st.spotlight.in_sight(ui.ctx());
    if pictured {
        ui.set_width(PICTURE);
    } else {
        ui.set_max_width(PICTURE);
    }
    ui.spacing_mut().item_spacing.y = 4.0;
    let (name, version) = variants::names(view, id);
    let info = view.info(id);
    let meta = view.data.items.get(&id);
    let worn = view.worn_set.contains(&id);
    if pictured {
        picture(ui, p, view, st, id, &name);
        ui.add_space(2.0);
    }
    ui.add(egui::Label::new(RichText::new(&name).size(14.0).strong().color(p.ink)).wrap());
    if let Some(version) = version {
        ui.add(egui::Label::new(RichText::new(version).size(11.5).color(p.muted)).wrap());
    }
    if let Some(store) = info.as_ref().and_then(maker) {
        fact(ui, "building-store", p.muted, &store, p.muted);
    }
    ui.add_space(2.0);
    if let Some(spot) = view.spot(id) {
        fact(ui, spot_icon(&spot), p.violet_light, &view.spot_label(&spot), p.ink);
    }
    let point = view.points.get(&id).copied().unwrap_or(0);
    if let Some(line) = where_line(view, info.as_ref(), worn, point) {
        let (icon, tint) = if worn {
            ("check", p.violet_light)
        } else {
            ("map-pin-filled", p.muted)
        };
        fact(ui, icon, tint, &line, p.ink);
    }
    if let Some(line) = worn_line(meta, worn, now()) {
        fact(ui, "hanger-2-filled", p.muted, &line, p.muted);
    }
    if let Some(info) = &info {
        body_line(ui, p, view, st, info);
        if !info.copy {
            fact(ui, "copy-off", p.muted, aurora_i18n::tr!("outfit-studio-preview-no-copy"), p.muted);
        }
    }
    let categories: Vec<String> = info
        .as_ref()
        .map(|info| {
            tagging::effective(view.data, info, view.points.get(&id).copied())
                .iter()
                .map(|c| category_label(view.data, c))
                .collect()
        })
        .unwrap_or_default();
    if !categories.is_empty() {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for name in &categories {
                pill(ui, p, name);
            }
        });
    }
    if !hint.is_empty() {
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(hint).size(11.0).color(p.muted)).wrap());
    }
}

/// The item's picture, square, the width of the preview, with the marks of
/// its wardrobe card: the worn check at its top right, the favourite star
/// at its top left; the placeholder when it has no picture (yet).
fn picture(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, id: Uuid, name: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(PICTURE), Sense::hover());
    match item_picture(st, view, id) {
        Some(t) => {
            ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, p.field);
            paint_cover(ui, rect, t);
            extra_icons::corner(ui, p, view, id, rect, false);
        }
        None => placeholder::paint(ui, p, rect, name, view.glyph(id, p)),
    }
    let painter = ui.painter();
    if view.worn_set.contains(&id) {
        let center = pos2(rect.right() - 16.0, rect.top() + 16.0);
        painter.circle_filled(center, 11.0, p.violet);
        paint_glyph(ui, "check", Rect::from_center_size(center, Vec2::splat(14.0)), p.on_accent);
    }
    if view.data.items.get(&id).is_some_and(|m| m.favorite) {
        let center = pos2(rect.left() + 16.0, rect.top() + 16.0);
        painter.circle_filled(center, 12.0, p.panel);
        paint_glyph(ui, "star-filled", Rect::from_center_size(center, Vec2::splat(17.0)), p.amber);
    }
}

/// One fact: its icon, then its text, wrapped under itself.
fn fact(ui: &mut egui::Ui, icon: &str, tint: egui::Color32, text: &str, color: egui::Color32) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        widgets::glyph(ui, icon, tint, ICON);
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).wrap());
    });
}

/// Whether the item is on, and where it sits: "Worn now", "Worn now, on
/// Chest"; for an attachment that is not worn, the point saved with it,
/// where Wear puts it ("Goes on Left Ear").
fn where_line(view: &View, info: Option<&ItemInfo>, worn: bool, point: u8) -> Option<String> {
    if worn {
        return Some(if point == 0 {
            aurora_i18n::tr!("outfit-studio-preview-worn-now").to_string()
        } else {
            aurora_i18n::tr!("outfit-studio-preview-worn-on", point = point_label(view.world, point))
        });
    }
    let saved = info.and_then(ItemInfo::saved_point).filter(|at| *at != 0)?;
    Some(aurora_i18n::tr!(
        "outfit-studio-preview-goes-on",
        point = point_label(view.world, saved)
    ))
}

/// The bodies the item is made for (`fit::item_brands`), set against the
/// body worn now when the Studio knows it (`select::worn_body`, the "Fits
/// my body" filter's): the success colour when it is one of them, the
/// warning colour and the worn body named when it is not.
fn body_line(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, info: &ItemInfo) {
    let brands = fit::item_brands(info);
    if brands.is_empty() {
        return;
    }
    let names = brands.iter().map(|b| b.name()).collect::<Vec<_>>().join(", ");
    match select::worn_body(view, st) {
        Some(body) if !brands.contains(&body) => {
            let line = aurora_i18n::tr!("outfit-studio-preview-not-for-body", brands = names, body = body.name());
            fact(ui, "body-scan", p.warn, &line, p.ink);
        }
        body => {
            let tint = if body.is_some() { p.success } else { p.violet_light };
            let line = aurora_i18n::tr!("outfit-studio-preview-made-for", brands = names);
            fact(ui, "body-scan", tint, &line, p.ink);
        }
    }
}

/// The store an item comes from, when its name says it plainly: a tag in
/// brackets at its start ("[Store] Dress"), a name before "::", " | " or a
/// colon ("SOLENE: Autumn Lipstick"), a name in capitals before a dash
/// ("VESNA - Alpha"); else a tag in brackets at the start of its own
/// folder. Nothing when in doubt: a wrong store misleads more than none.
/// A body's name ("[LEGACY] Top") is no store: the bodies have their own
/// line (`body_line`).
fn maker(info: &ItemInfo) -> Option<String> {
    maker_in(&info.name, true).or_else(|| info.folders.first().and_then(|folder| maker_in(folder, false)))
}

/// The store `text` names: a tag in brackets at its start, and with
/// `loose` (an item's own name, never a folder's: "Clothes: Summer") the
/// head before a separator.
fn maker_in(text: &str, loose: bool) -> Option<String> {
    let text = text.trim();
    let head = bracketed(text).or_else(|| if loose { separated(text) } else { None })?;
    let store = head.trim_matches(|c: char| !c.is_alphanumeric());
    let letters = store.chars().filter(|c| c.is_alphabetic()).count();
    // beside a small word, a short code in capitals reads as `fit` reads it
    // in a name ("[LEG] Top" is for the Legacy body)
    let body = !fit::brands_in(&format!("{store} z")).is_empty();
    (letters >= 2
        && !store.starts_with(|c: char| c.is_ascii_digit())
        && store.split_whitespace().count() <= 3
        && store.chars().count() <= 24
        && !NOT_STORES.contains(&store.to_lowercase().as_str())
        && !body)
        .then(|| store.to_string())
}

/// What a pair of brackets opening `text` holds, when more follows it.
fn bracketed(text: &str) -> Option<&str> {
    let open = text.chars().next()?;
    let (_, close) = BRACKETS.iter().copied().find(|(o, _)| *o == open)?;
    let inner = &text[open.len_utf8()..];
    let end = inner.find(close)?;
    let rest = &inner[end + close.len_utf8()..];
    (!rest.trim().is_empty()).then_some(&inner[..end])
}

/// The head of a name before the first separator that ends a store's
/// name: "::", " | " or ": " whatever the case, " - " only after capitals
/// ("VESNA - Alpha", not "Summer Dress - Red"); none when nothing follows.
fn separated(text: &str) -> Option<&str> {
    let first = ["::", " | ", ": "]
        .iter()
        .filter_map(|sep| text.find(sep).map(|at| (at, sep.len())))
        .min();
    if let Some((at, len)) = first {
        return (!text[at + len..].trim().is_empty()).then_some(&text[..at]);
    }
    let (head, rest) = text.split_once(" - ")?;
    let capitals = head.chars().any(char::is_alphabetic) && head.chars().all(|c| !c.is_alphabetic() || c.is_uppercase());
    (capitals && !rest.trim().is_empty()).then_some(head)
}

/// "Worn 3 times · last 2 days ago", "Not worn yet"; nothing for an item
/// worn now that the Studio has not counted yet (it was on before the
/// Studio first looked, `App::count_worn_for_studio`).
pub(super) fn worn_line(meta: Option<&model::ItemMeta>, worn_now: bool, now: i64) -> Option<String> {
    let count = meta.map_or(0, |m| m.wear_count);
    match (count, meta.and_then(|m| m.last_worn)) {
        (0, _) if worn_now => None,
        (0, _) => Some(aurora_i18n::tr!("outfit-studio-preview-not-worn").to_string()),
        (count, Some(at)) => Some(aurora_i18n::tr!(
            "outfit-studio-preview-worn",
            count = count,
            age = age_label(at, now)
        )),
        (count, None) => Some(aurora_i18n::tr!("outfit-studio-preview-worn-count", count = count)),
    }
}

/// A category as a small pill: the wardrobe's tag before its name. Painted
/// only: nothing in a tooltip is clickable.
fn pill(ui: &mut egui::Ui, p: &Palette, label: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), egui::FontId::proportional(11.0), p.ink);
    let size = Vec2::new(6.0 + 12.0 + 4.0 + galley.size().x + 8.0, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, p.raised);
    paint_glyph(
        ui,
        "tag-filled",
        Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(12.0)),
        p.violet_light,
    );
    widgets::paint_row_text(ui.painter(), galley, rect.left() + 22.0, rect.center().y, p.ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worn_line_counts_and_says_when() {
        let now = 10 * 86_400;
        assert!(worn_line(None, false, now).is_some(), "never worn: says so");
        assert_eq!(worn_line(None, true, now), None, "on now, not counted yet: nothing");
        let meta = model::ItemMeta {
            wear_count: 3,
            last_worn: Some(now - 2 * 86_400),
            ..Default::default()
        };
        let line = worn_line(Some(&meta), true, now).expect("counted");
        assert!(line.contains('3'), "{line}");
        let counted = model::ItemMeta {
            wear_count: 1,
            ..Default::default()
        };
        assert!(worn_line(Some(&counted), false, now).is_some());
    }

    fn item(name: &str, folders: &[&str]) -> ItemInfo {
        ItemInfo {
            id: Uuid::from_u128(1),
            name: name.into(),
            asset_type: model::AT_CLOTHING,
            flags_type: wt::SHIRT,
            copy: true,
            folders: folders.iter().map(|f| (*f).to_string()).collect(),
        }
    }

    fn store(name: &str) -> Option<String> {
        maker(&item(name, &[]))
    }

    #[test]
    fn the_store_is_read_where_the_name_says_it_plainly() {
        assert_eq!(store("[NOVA] Hud (2.1)").as_deref(), Some("NOVA"));
        assert_eq!(store("{Moon} Silk Dress").as_deref(), Some("Moon"));
        assert_eq!(store("【Sakura】 Kimono").as_deref(), Some("Sakura"));
        assert_eq!(store("SOLENE: Autumn Lipstick").as_deref(), Some("SOLENE"));
        assert_eq!(store("Velvet Room :: Boots").as_deref(), Some("Velvet Room"));
        assert_eq!(store("VESNA - Alpha - Eyes").as_deref(), Some("VESNA"));
        assert_eq!(store("#ARDEN X MIRELLE - Sneakers").as_deref(), Some("ARDEN X MIRELLE"));
    }

    #[test]
    fn no_store_when_in_doubt() {
        assert_eq!(store("Winter Party - EvoX - Lip tint"), None, "a dash after small letters");
        assert_eq!(store("Melina Scalp Alpha - Size 08"), None);
        assert_eq!(store("#29 Tangerine - Garden / C"), None, "a number is no store");
        assert_eq!(store("Harmony Arm [Action HUD]"), None, "brackets at the end");
        assert_eq!(store("[NOVA]"), None, "nothing after the tag");
        assert_eq!(store("[Box] Shoes"), None, "what is in the box");
        assert_eq!(store("HUD - Gloves"), None);
        assert_eq!(store("Hair: Long Brown"), None, "a kind of piece");
        assert_eq!(store("Size: M"), None);
        assert_eq!(store("Top: red | blue"), None, "the first separator counts");
        assert_eq!(store("[The Longest Store Name Ever Written] Top"), None, "a sentence");
    }

    #[test]
    fn a_body_is_no_store() {
        assert_eq!(store("[LEGACY] Top"), None);
        assert_eq!(store("[LEG] Top"), None, "a body's code in capitals");
        assert_eq!(store("MAITREYA - Jeans"), None);
    }

    #[test]
    fn a_folder_gives_its_tag_only() {
        let dress = item("Garden Dress", &["[Tangerine] Garden", "Clothes"]);
        assert_eq!(maker(&dress).as_deref(), Some("Tangerine"));
        let summer = item("Red Dress", &["Clothes: Summer"]);
        assert_eq!(maker(&summer), None, "a folder's colon names a folder, not a store");
        let own = item("[NOVA] Hud", &["[Other] Things"]);
        assert_eq!(maker(&own).as_deref(), Some("NOVA"), "the name's own tag first");
    }
}
