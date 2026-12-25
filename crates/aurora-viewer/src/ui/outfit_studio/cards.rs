//! The wardrobe's cards laid out and drawn (Outfit Studio, Aurora's own):
//! how many columns a row takes and how wide its cards are, so that the
//! cards fill the column to its edge; the card size menu; Ctrl and the
//! mouse wheel over the cards to change that size, as over the inventory's
//! tiles (`ui::inventory::aurora::gallery`); and the parts of a card that
//! `paint_card` puts together: the picture, the name broken only at its
//! spaces (`word_rows`), and the badges of a picture's corner (`badges`:
//! HUD, alpha, demo, versions, favourite, rights), which the look's pictures
//! carry too, and the tags of what goes on with a product's card along its
//! foot (`contents`: bangs, hat, alpha, HUD).

use super::*;
use crate::world::outfit_studio::CardSize;
use aurora_net::inventory::InvItem;

/// Between a card's name and its edges: above and below.
const NAME_PAD: f32 = 4.0;
/// Between a card's name and its edges: left and right.
const NAME_INSET: f32 = 6.0;
/// Cards at least this wide write their name a little larger.
const LARGE_TEXT: f32 = 132.0;
/// The worn mark's accent along the foot of the picture.
pub(super) const WORN_BAR: f32 = 3.0;
/// The icon of the card size menu and of its rows.
const SIZE_ICON: &str = "layout-cards-filled";
/// The HUDs' icon, as on their place (`place_icon`): a HUD's badge where its
/// word does not fit, and its placeholder (`item_glyph`).
pub(super) const HUD_ICON: &str = "device-gamepad-2-filled";
/// The most places a picture's badges take; past it, the last place is a
/// dot saying there are more (the item's preview tells them all).
const MAX_BADGES: usize = 3;
/// Between two badges.
const BADGE_GAP: f32 = 2.0;
/// How opaque the glass under a badge is, so that it reads over any picture.
const GLASS: f32 = 0.88;
/// A picture at least this wide keeps its other top corner free for the
/// mark that sits there (a card's worn check, a worn piece's cross); the
/// look's smallest pictures show their cross only under the pointer, and a
/// HUD's tag matters more there.
const BADGE_RESERVE_FROM: f32 = 56.0;

/// The width a card of each size aims at: Medium (`CARD`) gives the
/// usual three cards a row, Small one more, Large one fewer and pictures
/// half as big again.
fn target(size: CardSize) -> f32 {
    match size {
        CardSize::Small => 84.0,
        CardSize::Medium => CARD,
        CardSize::Large => 160.0,
    }
}

/// The column count nearest to `target` wide cards in `width`.
fn natural(width: f32, target: f32) -> usize {
    (((width + CARD_GAP) / (target + CARD_GAP)).round() as usize).max(1)
}

/// The columns of a row `width` wide for cards of `size`. Each size takes
/// at least one column more (Small) or fewer (Large) than Medium where the
/// width allows it, so that every step of the menu or of the wheel shows.
fn columns(width: f32, size: CardSize) -> usize {
    let medium = natural(width, target(CardSize::Medium));
    match size {
        CardSize::Small => natural(width, target(CardSize::Small)).max(medium + 1),
        CardSize::Medium => medium,
        CardSize::Large => natural(width, target(CardSize::Large)).min(medium.saturating_sub(1).max(1)),
    }
}

/// Where a grid's cards go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    /// The rows' width: the whole width, less the scroll bar's strip when
    /// the cards scroll.
    pub width: f32,
    pub columns: usize,
    /// A card's width, and the side of its picture.
    pub card: f32,
    pub rows: usize,
}

/// Lays `count` cards of `size` out in a room `width` by `height`: the
/// column count of the size, the cards stretched so that a row fills the
/// width exactly. The scroll bar's `strip` is given up only when the cards
/// need to scroll, so a short list leaves no empty strip at the right.
/// `name` gives the room under a card's picture for its width.
pub(super) fn layout(width: f32, height: f32, strip: f32, count: usize, size: CardSize, name: impl Fn(f32) -> f32) -> Layout {
    let fit = |width: f32| {
        let columns = columns(width, size);
        let card = ((width - CARD_GAP * (columns as f32 - 1.0)) / columns as f32).max(1.0);
        Layout {
            width,
            columns,
            card,
            rows: count.div_ceil(columns),
        }
    };
    let whole = fit(width);
    let tall = whole.rows as f32 * (whole.card + name(whole.card) + CARD_GAP) - CARD_GAP;
    if tall <= height { whole } else { fit((width - strip).max(1.0)) }
}

/// The font of a card's name: a little larger on the wide cards.
fn name_font(card: f32) -> egui::FontId {
    egui::FontId::proportional(if card >= LARGE_TEXT { 12.5 } else { 11.5 })
}

/// The room under a card's picture: two lines of its name and their
/// margins, measured in the font as the user scales it.
pub(super) fn name_height(ui: &egui::Ui, card: f32) -> f32 {
    let row = ui.fonts_mut(|f| f.row_height(&name_font(card)));
    (2.0 * row + 2.0 * NAME_PAD).max(CARD_NAME)
}

/// A card's name under its picture `pic`, on two lines at most, broken at
/// its spaces and cut with an ellipsis (`name_galley`); the whole name is in
/// the card's preview.
pub(super) fn paint_name(painter: &egui::Painter, p: &Palette, rect: Rect, pic: Rect, name: &str) {
    let width = (rect.width() - 2.0 * NAME_INSET).max(1.0);
    let galley = name_galley(painter, name, name_font(rect.width()), p.ink, width, 2);
    painter.galley(pos2(rect.left() + NAME_INSET, pic.bottom() + NAME_PAD), galley, p.ink);
}

/// A name laid out on at most `rows` rows of `width`: as it is when it fits
/// on one, else broken at its spaces and never inside a word (`word_rows`),
/// so that "LEDERJACKE" on a small card reads "LEDERJA…", not "LEDERJACK"
/// over "E" as egui's wrapping breaks a word longer than the row.
pub(super) fn name_galley(
    painter: &egui::Painter,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    width: f32,
    rows: usize,
) -> Arc<egui::Galley> {
    let text = text.trim();
    let whole = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if whole.size().x <= width {
        return whole;
    }
    let broken = rows_text(painter, text, &font, 0.0, whole.size().x, width, rows);
    painter.layout_no_wrap(broken, font, color)
}

/// `text` in `font`, `spacing` between its letters, broken into rows for
/// `width` (`word_rows`); `drawn`, its width on one line as egui lays it
/// out. egui gives a glyph's width at the face's nominal size: the line
/// laid out scales them to what is drawn (the faces' own scale and the
/// viewer's text scale).
pub(super) fn rows_text(
    painter: &egui::Painter,
    text: &str,
    font: &egui::FontId,
    spacing: f32,
    drawn: f32,
    width: f32,
    rows: usize,
) -> String {
    painter.fonts_mut(|f| {
        let nominal: f32 = text.chars().map(|c| f.glyph_width(font, c) + spacing).sum();
        let scale = if nominal > 0.0 { drawn / nominal } else { 1.0 };
        word_rows(text, width, rows, &mut |c: char| (f.glyph_width(font, c) + spacing) * scale)
    })
}

/// `text` on at most `rows` rows no wider than `width`, each character as
/// wide as `advance` says, joined by '\n' to be laid out without wrapping:
/// broken at its spaces, and between the characters of Chinese and
/// Japanese, which take none; never inside a word. A word longer than a
/// whole row is cut with "…" and the next word starts the next row; the
/// last row ends with "…" when the text goes on.
pub(super) fn word_rows(text: &str, width: f32, rows: usize, advance: &mut dyn FnMut(char) -> f32) -> String {
    if rows == 0 {
        return String::new();
    }
    let space = advance(' ');
    let ellipsis = advance('…');
    let mut fill = Rows {
        out: String::with_capacity(text.len() + 4),
        width,
        rows,
        row: 1,
        used: None,
        space,
        ellipsis,
        advance,
    };
    'words: for word in text.split_whitespace() {
        let mut spaced = true;
        let mut start = 0;
        for (i, c) in word.char_indices() {
            if !breakable(c) {
                continue;
            }
            // the run before it, then the character on its own
            let end = i + c.len_utf8();
            for piece in [&word[start..i], &word[i..end]] {
                if piece.is_empty() {
                    continue;
                }
                if !fill.push(piece, spaced) {
                    break 'words;
                }
                spaced = false;
            }
            start = end;
        }
        if start < word.len() && !fill.push(&word[start..], spaced) {
            break;
        }
    }
    let mut out = fill.out;
    if out.ends_with('\n') {
        out.pop();
    }
    out
}

/// The rows `word_rows` fills.
struct Rows<'a> {
    out: String,
    width: f32,
    rows: usize,
    /// The row being filled, from 1.
    row: usize,
    /// How wide the row is so far; none while it holds nothing.
    used: Option<f32>,
    space: f32,
    ellipsis: f32,
    advance: &'a mut dyn FnMut(char) -> f32,
}

impl Rows<'_> {
    /// Adds `piece`, after a space when `spaced`; false once the rows are full.
    fn push(&mut self, piece: &str, spaced: bool) -> bool {
        let wide: f32 = piece.chars().map(|c| (self.advance)(c)).sum();
        let gap = if spaced && self.used.is_some() { self.space } else { 0.0 };
        let at = self.used.unwrap_or(0.0) + gap;
        if at + wide <= self.width {
            if gap > 0.0 {
                self.out.push(' ');
            }
            self.out.push_str(piece);
            self.used = Some(at + wide);
            return true;
        }
        if self.used.is_some() && self.row < self.rows {
            self.next_row();
            if wide <= self.width {
                self.out.push_str(piece);
                self.used = Some(wide);
                return true;
            }
        }
        // a word longer than a whole row, or the last row full: what fits of
        // it, then the ellipsis
        let gap = if spaced && self.used.is_some() { self.space } else { 0.0 };
        let room = self.width - self.used.unwrap_or(0.0) - gap - self.ellipsis;
        let mut taken = 0.0;
        let mut first = true;
        for c in piece.chars() {
            let w = (self.advance)(c);
            if taken + w > room {
                break;
            }
            if first && gap > 0.0 {
                self.out.push(' ');
            }
            first = false;
            self.out.push(c);
            taken += w;
        }
        if first {
            // nothing of the word fits: the ellipsis follows the row, which
            // gives up its last characters when the ellipsis needs them
            let mut used = self.used.unwrap_or(0.0);
            while used + self.ellipsis > self.width {
                match self.out.pop() {
                    Some('\n') => {
                        self.out.push('\n');
                        break;
                    }
                    Some(c) => used -= (self.advance)(c),
                    None => break,
                }
            }
            while self.out.ends_with(' ') {
                self.out.pop();
            }
        }
        self.out.push('…');
        if self.row >= self.rows {
            return false;
        }
        self.next_row();
        true
    }

    fn next_row(&mut self) {
        self.out.push('\n');
        self.row += 1;
        self.used = None;
    }
}

/// Whether a row may break before and after `c` with no space around it:
/// the ideographs, kana and full-width forms of Chinese and Japanese, which
/// put no spaces between words.
fn breakable(c: char) -> bool {
    matches!(c,
        '\u{3000}'..='\u{30FF}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FF00}'..='\u{FFEF}')
}

/// The middle square of a picture `[w, h]` in texture coordinates, as
/// `paint_cover` cuts it.
fn cover_uv([w, h]: [usize; 2]) -> Rect {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    if w > h {
        let m = (1.0 - h / w) / 2.0;
        Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
    } else {
        let m = (1.0 - w / h) / 2.0;
        Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
    }
}

/// A card's picture over the whole top of the card: its upper corners
/// follow the card's, its lower ones meet the name square.
pub(super) fn paint_picture(ui: &egui::Ui, pic: Rect, texture: &egui::TextureHandle) {
    let radius = ui.visuals().window_corner_radius;
    egui::Image::new(texture)
        .uv(cover_uv(texture.size()))
        .corner_radius(egui::CornerRadius { sw: 0, se: 0, ..radius })
        .tint(widgets::PICTURE_TINT)
        .paint_at(ui, pic);
}

/// The side of a card's badges (worn, favourite, picked): a little larger
/// on the large cards.
pub(super) fn badge_side(card: f32) -> f32 {
    (card * 0.16).clamp(16.0, 22.0)
}

/// A mark on a picture's corner, the most telling first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Badge {
    Hud,
    Alpha,
    /// The versions grouped on the card (`variants::count`).
    Versions(usize),
    Favorite,
    NoCopy,
    NoModify,
    /// The maker's demo, with all its versions (`demos::is_demo`).
    Demo,
}

impl Badge {
    /// The word a badge writes, when it writes one.
    fn word(self) -> Option<String> {
        match self {
            Badge::Hud => Some(aurora_i18n::tr!("outfit-studio-badge-hud").to_owned()),
            Badge::Alpha => Some(aurora_i18n::tr!("outfit-studio-badge-alpha").to_owned()),
            Badge::Versions(count) => Some(format!("×{count}")),
            Badge::Demo => Some(aurora_i18n::tr!("outfit-studio-badge-demo").to_owned()),
            Badge::Favorite | Badge::NoCopy | Badge::NoModify => None,
        }
    }

    /// The icon of a badge without a word, and of a word's compact form.
    fn icon(self) -> &'static str {
        match self {
            Badge::Hud => HUD_ICON,
            Badge::Alpha => "layers-subtract",
            Badge::Versions(_) => "stack-2-filled",
            Badge::Favorite => "star-filled",
            Badge::NoCopy => "copy-off",
            Badge::NoModify => "pencil-off",
            Badge::Demo => super::demos::ICON,
        }
    }

    /// Its face and its ink: what kind of piece it is on the accent, the
    /// rest on a dark glass; the rights a piece lacks in a quieter ink, most
    /// worn pieces being no modify.
    fn colors(self, p: &Palette) -> (egui::Color32, egui::Color32) {
        let glass = p.panel.gamma_multiply(GLASS);
        match self {
            Badge::Hud | Badge::Alpha => (p.violet, p.on_accent),
            Badge::Favorite => (glass, p.amber),
            Badge::Demo => (glass, p.warn),
            Badge::Versions(_) => (glass, p.ink),
            Badge::NoCopy | Badge::NoModify => (glass, p.muted),
        }
    }
}

/// Whether an inventory item is a HUD: an object on a HUD point now
/// (`worn_point`), else saved with one, as the Studio's places read it
/// (`board::place_of`); an object on no point at all, never worn, when its
/// name says so ("Lara HUD", "[NOVA] Hud (2.1)"). An object worn or saved
/// elsewhere is no HUD whatever its name ("Hair with HUD").
pub(super) fn hud(it: &InvItem, worn_point: Option<u8>) -> bool {
    if it.asset_type != model::AT_OBJECT {
        return false;
    }
    let saved = (it.flags & 0xff) as u8;
    match worn_point.filter(|at| *at != 0).or((saved != 0).then_some(saved)) {
        Some(point) => model::is_hud_point(point),
        None => names_hud(&it.name),
    }
}

/// Whether `name` holds the word "HUD" (or "HUDs"), in any case, not inside
/// a longer word ("Huddle").
fn names_hud(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.windows(3).enumerate().any(|(i, word)| {
        let after = match bytes.get(i + 3) {
            Some(b's' | b'S') => bytes.get(i + 4),
            other => other,
        };
        word.eq_ignore_ascii_case(b"hud")
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
            && after.is_none_or(|b| !b.is_ascii_alphanumeric())
    })
}

/// What kind of piece an item is, when its badge says it: a HUD (`hud`), an
/// alpha layer.
fn kind_of(it: &InvItem, worn_point: Option<u8>) -> Option<Badge> {
    if hud(it, worn_point) {
        Some(Badge::Hud)
    } else if it.asset_type == model::AT_CLOTHING && (it.flags & 0xff) as u8 == wt::ALPHA {
        Some(Badge::Alpha)
    } else {
        None
    }
}

/// The rights its creator kept that an item's badges name, no copy and no
/// modify, as the agent holds them: the inventory's own rule
/// (`actions::held`, LLViewerInventoryItem::getPermissionMask), never a
/// mask read here. Shown only; nothing is allowed or refused by them.
fn kept_rights(inv: &Inventory, it: &InvItem) -> (bool, bool) {
    let held = actions::held(inv, it);
    (held & actions::COPY == 0, held & actions::MODIFY == 0)
}

/// The badges of `id`, the most telling first, and how many there are; the
/// rights it lacks only where they are asked for (`rights`).
fn badge_list(view: &View, id: Uuid, rights: bool) -> ([Badge; 6], usize) {
    let mut list = [Badge::Favorite; 6];
    let mut count = 0;
    let Some(it) = view.inv().items.get(&id) else {
        return (list, 0);
    };
    let (no_copy, no_modify) = kept_rights(view.inv(), it);
    let versions = super::variants::count(view, id);
    let favorite = view.data.items.get(&id).is_some_and(|m| m.favorite);
    for badge in [
        kind_of(it, view.points.get(&id).copied()),
        super::demos::is_demo(view, id).then_some(Badge::Demo),
        (versions > 1).then_some(Badge::Versions(versions)),
        favorite.then_some(Badge::Favorite),
        (rights && no_copy).then_some(Badge::NoCopy),
        (rights && no_modify).then_some(Badge::NoModify),
    ]
    .into_iter()
    .flatten()
    {
        list[count] = badge;
        count += 1;
    }
    (list, count)
}

/// What a picture's corner shows of its badges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    /// The badges shown, from the first.
    count: usize,
    /// The first in its compact form: its icon for its word.
    compact: bool,
    /// A dot after them for the badges left out.
    more: bool,
}

/// Which badges `widths` wide fit side by side, `BADGE_GAP` apart, in
/// `room`: as many as fit in `MAX_BADGES` places, the last place given to
/// a `dot` wide mark when some are left out; the first one `compact` wide
/// only when its whole width leaves no room even for itself.
fn fit_badges(widths: &[f32], compact: f32, dot: f32, room: f32) -> Shown {
    for small in [false, true] {
        for count in (1..=widths.len().min(MAX_BADGES)).rev() {
            let more = count < widths.len();
            if more && count == MAX_BADGES {
                continue;
            }
            let first = if small { compact.min(widths[0]) } else { widths[0] };
            let rest: f32 = widths[1..count].iter().map(|w| BADGE_GAP + w).sum();
            let used = first + rest + if more { BADGE_GAP + dot } else { 0.0 };
            if used <= room {
                return Shown {
                    count,
                    compact: small && compact < widths[0],
                    more,
                };
            }
        }
    }
    Shown {
        count: 0,
        compact: false,
        more: !widths.is_empty() && dot <= room,
    }
}

/// The height of a picture's badges: a small row's.
fn badge_height(picture: f32) -> f32 {
    (picture * 0.13).clamp(14.0, 18.0).round()
}

/// Between a picture's badges and its edges.
pub(super) fn badge_inset(picture: f32) -> f32 {
    (picture * 0.04).clamp(3.0, 5.0).round()
}

/// The strip a picture's badges take along its top, their margin included,
/// which the placeholder's icon and brand keep clear (`placeholder::paint`).
pub(super) fn badge_strip(picture: f32) -> f32 {
    badge_height(picture) + badge_inset(picture)
}

/// The badges of the item `id` in the top-left corner of its picture
/// `rect`, in one style wherever the Studio shows an item (the wardrobe's
/// cards, the look's pictures): what kind of piece it is ("HUD", "Alpha")
/// on the accent's face; that it is a demo, the versions grouped on its
/// card ("×3"), the favourite star and, under the pointer, the rights its
/// creator kept (no copy, no modify) on a dark glass that reads over any
/// picture. A strip one small row high and `MAX_BADGES` places long at
/// most: what does not fit folds into a dot, and a picture wide enough
/// keeps its other top corner free for the mark that sits there. Worn is no badge: a card shows it its own way
/// (`paint_card`) and every piece of the look is worn.
pub(super) fn badges(ui: &egui::Ui, p: &Palette, view: &View, id: Uuid, rect: Rect) {
    if rect.width() < 24.0 {
        return;
    }
    // most of what a shop sells is no modify: the marks would sit on every
    // picture, so they wait for the pointer
    let (list, count) = badge_list(view, id, ui.rect_contains_pointer(rect));
    if count == 0 {
        return;
    }
    let h = badge_height(rect.width());
    let inset = badge_inset(rect.width());
    let reserve = if rect.width() >= BADGE_RESERVE_FROM {
        badge_side(rect.width()) + 9.0
    } else {
        inset
    };
    let room = rect.width() - inset - reserve;
    let painter = ui.painter_at(rect);
    let font = egui::FontId::new((h * 0.62).max(9.0), crate::ui::fonts::semibold(ui.ctx()));
    let pad = (h * 0.32).round();
    let mut widths = [h; 6];
    let mut words: [Option<Arc<egui::Galley>>; 6] = Default::default();
    for (i, badge) in list[..count].iter().enumerate() {
        if let Some(word) = badge.word() {
            let galley = painter.layout_no_wrap(word, font.clone(), badge.colors(p).1);
            widths[i] = (galley.size().x + 2.0 * pad).max(h).round();
            words[i] = Some(galley);
        }
    }
    let dot = (h * 0.8).round();
    let shown = fit_badges(&widths[..count], h, dot, room);
    let radius = widgets::inner_radius(ui.visuals());
    let top = rect.top() + inset;
    let mut x = rect.left() + inset;
    for (i, badge) in list[..count].iter().enumerate().take(shown.count) {
        let compact = i == 0 && shown.compact;
        let at = Rect::from_min_size(pos2(x, top), Vec2::new(if compact { h } else { widths[i] }, h));
        let (face, ink) = badge.colors(p);
        painter.rect_filled(at, radius, face);
        match words[i].take().filter(|_| !compact) {
            Some(galley) => widgets::paint_ink_centered(&painter, galley, at.center(), ink),
            None => paint_glyph(ui, badge.icon(), Rect::from_center_size(at.center(), Vec2::splat(h * 0.72)), ink),
        }
        x = at.right() + BADGE_GAP;
    }
    if shown.more {
        let at = Rect::from_min_size(pos2(x, top), Vec2::new(dot, h));
        painter.rect_filled(at, radius, p.panel.gamma_multiply(GLASS));
        paint_glyph(ui, "dots", Rect::from_center_size(at.center(), Vec2::splat(h * 0.7)), p.ink);
    }
}

/// The tags along the foot of a product card's picture `rect`
/// (`variants::tags`): what goes on with the card, its extras by the
/// maker's word ("Bangs", "Hat"), its alpha and its HUD, in the badges'
/// size and on their dark glass, so that they read as "with it" beside the
/// corner's badges of what the piece itself is. Above the worn mark's
/// accent, the other corner kept for the selection's check; what does not
/// fit folds into a dot as the corner's badges do.
pub(super) fn contents(ui: &egui::Ui, p: &Palette, view: &View, id: Uuid, rect: Rect, worn: bool) {
    if rect.width() < BADGE_RESERVE_FROM {
        return;
    }
    let tags = super::variants::tags(view, id);
    if tags.is_empty() {
        return;
    }
    let h = badge_height(rect.width());
    let inset = badge_inset(rect.width());
    let room = rect.width() - inset - (badge_side(rect.width()) + 9.0);
    let painter = ui.painter_at(rect);
    let font = egui::FontId::new((h * 0.62).max(9.0), crate::ui::fonts::semibold(ui.ctx()));
    let pad = (h * 0.32).round();
    let glass = p.panel.gamma_multiply(GLASS);
    let galleys: Vec<Arc<egui::Galley>> = tags
        .into_iter()
        .map(|tag| painter.layout_no_wrap(tag, font.clone(), p.ink))
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| (g.size().x + 2.0 * pad).max(h).round()).collect();
    let dot = (h * 0.8).round();
    // a word has no compact form: the first one fits whole or folds away
    let shown = fit_badges(&widths, widths[0], dot, room);
    let foot = if worn { WORN_BAR } else { 0.0 };
    let top = rect.bottom() - foot - inset - h;
    let radius = widgets::inner_radius(ui.visuals());
    let mut x = rect.left() + inset;
    for (galley, width) in galleys.into_iter().zip(&widths).take(shown.count) {
        let at = Rect::from_min_size(pos2(x, top), Vec2::new(*width, h));
        painter.rect_filled(at, radius, glass);
        widgets::paint_ink_centered(&painter, galley, at.center(), p.ink);
        x = at.right() + BADGE_GAP;
    }
    if shown.more {
        let at = Rect::from_min_size(pos2(x, top), Vec2::new(dot, h));
        painter.rect_filled(at, radius, glass);
        paint_glyph(ui, "dots", Rect::from_center_size(at.center(), Vec2::splat(h * 0.7)), p.ink);
    }
}

/// The card size menu: an icon button with the three sizes. It belongs in
/// the wardrobe's search row, next to the sort menu.
pub(super) fn card_size_menu(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out) {
    let size = view.data.view.card_size;
    let tip = aurora_i18n::tr!(
        "outfit-studio-card-size-tip",
        key = ui.ctx().format_modifiers(egui::Modifiers::COMMAND)
    );
    widgets::icon_menu(ui, p, SIZE_ICON, &tip, |ui| {
        for (choice, label) in [
            (CardSize::Small, aurora_i18n::tr!("outfit-studio-card-size-small")),
            (CardSize::Medium, aurora_i18n::tr!("outfit-studio-card-size-medium")),
            (CardSize::Large, aurora_i18n::tr!("outfit-studio-card-size-large")),
        ] {
            if menu::check(ui, p, SIZE_ICON, label, size == choice, true) {
                out.edits.push(Edit::CardSize(choice));
            }
        }
    });
}

/// Ctrl and the wheel over the cards (`area`) change their size, a size a
/// notch; a pinch's small steps add up to one. The window's own zoom keeps
/// Ctrl with + and −, as over the inventory's tiles.
pub(super) fn zoom(ui: &egui::Ui, size: CardSize, out: &mut Out, area: Rect) {
    let factor = ui.input(|i| i.zoom_delta());
    if !ui.rect_contains_pointer(area) || (factor - 1.0).abs() < 1e-4 {
        return;
    }
    let key = egui::Id::unique("outfit_studio_card_zoom");
    let total = ui.ctx().data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0) + factor.ln();
    let (steps, left) = zoom_steps(total);
    ui.ctx().data_mut(|d| d.insert_temp(key, left));
    let next = (0..steps.unsigned_abs()).fold(size, |s, _| s.step(steps > 0));
    if next != size {
        out.edits.push(Edit::CardSize(next));
    }
}

/// The steps in a sum of zoom logarithms, and what is left of it, counted
/// as the inventory's tiles count them (`gallery::zoom_steps`): a wheel
/// notch is egui's 40 points times 1/200, a logarithm of 0.2, and fires a
/// step on its own; a step starts the sum again, so that rounding never
/// adds up to a step no notch asked for.
fn zoom_steps(total: f32) -> (i32, f32) {
    const NOTCH: f32 = 0.2;
    if total.abs() < NOTCH * 0.75 {
        return (0, total);
    }
    ((total / NOTCH).round() as i32, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: f32 = 36.0;

    fn filled(lay: &Layout) -> f32 {
        lay.columns as f32 * lay.card + (lay.columns as f32 - 1.0) * CARD_GAP
    }

    #[test]
    fn the_cards_fill_the_row_to_its_edge_at_every_size() {
        for width in [260.0, 300.0, 350.0, 360.0, 431.5, 600.0] {
            for size in CardSize::ALL {
                let lay = layout(width, f32::INFINITY, 10.0, 40, size, |_| NAME);
                assert_eq!(lay.width, width, "no bar in an endless room");
                assert!((filled(&lay) - width).abs() < 1e-3, "{size:?} at {width}: {lay:?}");
            }
        }
    }

    #[test]
    fn the_bar_s_strip_is_given_up_only_when_the_cards_scroll() {
        let few = layout(350.0, 500.0, 10.0, 3, CardSize::Medium, |_| NAME);
        assert_eq!(few.width, 350.0);
        assert_eq!((few.columns, few.rows), (3, 1));
        let many = layout(350.0, 500.0, 10.0, 100, CardSize::Medium, |_| NAME);
        assert_eq!(many.width, 340.0);
        assert!((filled(&many) - 340.0).abs() < 1e-3);
        assert_eq!(many.rows, 100_usize.div_ceil(many.columns));
    }

    #[test]
    fn every_size_shows_a_different_row_where_the_width_allows() {
        for width in [300.0, 350.0, 430.0, 600.0] {
            let [small, medium, large] = CardSize::ALL.map(|size| columns(width, size));
            assert!(small > medium, "{width}: {small} {medium}");
            assert!(medium > large || large == 1, "{width}: {medium} {large}");
        }
        assert_eq!(columns(350.0, CardSize::Medium), 3, "the Studio's usual three cards a row");
        assert_eq!(columns(350.0, CardSize::Small), 4);
        assert_eq!(columns(350.0, CardSize::Large), 2);
        assert_eq!(columns(40.0, CardSize::Large), 1, "a narrow room keeps one column");
        assert!(CardSize::ALL.iter().all(|size| columns(0.0, *size) >= 1), "never none");
    }

    #[test]
    fn a_size_steps_one_at_a_time_and_holds_at_both_ends() {
        assert_eq!(CardSize::Medium.step(true), CardSize::Large);
        assert_eq!(CardSize::Medium.step(false), CardSize::Small);
        assert_eq!(CardSize::Large.step(true), CardSize::Large);
        assert_eq!(CardSize::Small.step(false), CardSize::Small);
        assert_eq!(CardSize::default(), CardSize::Medium);
    }

    #[test]
    fn a_wheel_notch_is_one_step_and_a_pinch_adds_up_to_one() {
        assert_eq!(zoom_steps(0.2), (1, 0.0));
        assert_eq!(zoom_steps(-0.4), (-2, 0.0));
        assert_eq!(zoom_steps(0.1), (0, 0.1));
        let (steps, left) = zoom_steps(0.1 + 0.06);
        assert_eq!((steps, left), (1, 0.0));
    }

    #[test]
    fn a_picture_is_cut_to_its_middle_square() {
        let wide = cover_uv([200, 100]);
        assert_eq!((wide.left(), wide.right(), wide.top(), wide.bottom()), (0.25, 0.75, 0.0, 1.0));
        let tall = cover_uv([100, 400]);
        assert_eq!((tall.left(), tall.right(), tall.top(), tall.bottom()), (0.0, 1.0, 0.375, 0.625));
        assert_eq!(cover_uv([0, 0]), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
    }

    /// `word_rows` with every character one point wide.
    fn rows_of(text: &str, width: f32, rows: usize) -> String {
        word_rows(text, width, rows, &mut |_| 1.0)
    }

    #[test]
    fn a_name_breaks_at_its_spaces() {
        assert_eq!(rows_of("Red Leather Jacket", 8.0, 2), "Red\nLeather…");
        assert_eq!(rows_of("Red Top", 20.0, 2), "Red Top");
        assert_eq!(rows_of("Red Leather", 20.0, 2), "Red Leather", "one row when it fits");
        assert_eq!(
            rows_of("  Red   Top  ", 20.0, 2),
            "Red Top",
            "the spaces around and between are one"
        );
        assert_eq!(rows_of("Silk Dress Blue", 10.0, 2), "Silk Dress\nBlue");
    }

    #[test]
    fn a_word_is_never_split_over_two_rows() {
        // the case of the screenshots: "LEDERJACK" over "E"
        assert_eq!(rows_of("LEDERJACKE", 7.0, 2), "LEDERJ…");
        let two = rows_of("LEDERJACKE schwarz", 7.0, 2);
        assert_eq!(two, "LEDERJ…\nschwarz", "the next word starts the next row");
        for text in ["LEDERJACKE", "Maitreya Lara Petite Sneakers", "[PALACE] Lola Top - Black"] {
            for width in [3.0, 6.0, 9.0, 14.0] {
                let out = rows_of(text, width, 2);
                assert!(out.lines().count() <= 2, "{text} at {width}: {out:?}");
                for row in out.lines() {
                    assert!(row.chars().count() as f32 <= width, "{text} at {width}: {out:?}");
                    // every row is whole words of the name, the last cut
                    // one ending with the ellipsis
                    for word in row.split(' ') {
                        let whole = word.trim_end_matches('…');
                        assert!(
                            word.ends_with('…') || text.split_whitespace().any(|w| w == whole),
                            "{text} at {width}: {out:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_last_row_ends_with_an_ellipsis_when_the_name_goes_on() {
        assert_eq!(rows_of("Red Leather Jacket", 8.0, 1), "Red Lea…");
        assert_eq!(rows_of("Red Leather Jacket", 11.0, 1), "Red Leathe…");
        assert_eq!(rows_of("Red Leather", 4.0, 1), "Red…", "no space before an ellipsis alone");
    }

    #[test]
    fn chinese_and_japanese_break_between_their_characters() {
        assert_eq!(rows_of("黒いワンピース", 4.0, 2), "黒いワン\nピース");
        assert_eq!(rows_of("黒いワンピースとブーツ", 4.0, 2), "黒いワン\nピース…");
        assert_eq!(rows_of("Dress 黒", 20.0, 2), "Dress 黒");
    }

    #[test]
    fn no_rows_no_text() {
        assert_eq!(rows_of("Red", 10.0, 0), "");
        assert_eq!(rows_of("", 10.0, 2), "");
        assert_eq!(rows_of("   ", 10.0, 2), "");
    }

    #[test]
    fn badges_fit_their_corner_and_fold_into_a_dot() {
        // a HUD word 27 wide and three icons 14 wide each
        let all = [27.0, 14.0, 14.0, 14.0];
        assert_eq!(
            fit_badges(&all[..2], 14.0, 11.0, 100.0),
            Shown {
                count: 2,
                compact: false,
                more: false
            }
        );
        let shown = fit_badges(&all, 14.0, 11.0, 100.0);
        assert_eq!((shown.count, shown.more), (2, true), "three places at most, the dot one of them");
        let shown = fit_badges(&all[..3], 14.0, 11.0, 100.0);
        assert_eq!((shown.count, shown.more), (3, false), "three badges take the three places");
        let narrow = fit_badges(&all, 14.0, 11.0, 44.0);
        assert_eq!(
            (narrow.count, narrow.compact, narrow.more),
            (1, false, true),
            "the HUD word, then the dot"
        );
        let tiny = fit_badges(&all[..1], 14.0, 11.0, 20.0);
        assert_eq!((tiny.count, tiny.compact), (1, true), "the HUD icon where its word does not fit");
        let none = fit_badges(&all, 14.0, 11.0, 12.0);
        assert_eq!((none.count, none.more), (0, true), "a dot alone");
        assert!(!fit_badges(&all, 14.0, 11.0, 5.0).more, "nothing where even a dot does not fit");
        assert_eq!(fit_badges(&[], 14.0, 11.0, 100.0).count, 0);
    }

    fn object(name: &str, saved: u8) -> InvItem {
        InvItem {
            name: name.into(),
            asset_type: model::AT_OBJECT,
            flags: u32::from(saved),
            ..Default::default()
        }
    }

    #[test]
    fn a_hud_is_read_from_its_point_then_from_its_name() {
        assert!(hud(&object("Lara Body", 33), None), "saved on a HUD point");
        assert!(hud(&object("Lara Body", 0), Some(35)), "worn on one");
        assert!(
            !hud(&object("Hair with HUD", 2), None),
            "saved on the skull: no HUD whatever its name"
        );
        assert!(!hud(&object("Lara HUD", 33), Some(2)), "worn on the skull now");
        assert!(hud(&object("[NOVA] Hud (2.1)", 0), None), "never worn: its name says it");
        assert!(hud(&object("Body HUDs", 0), None));
        assert!(hud(&object("HUD", 0), None));
        assert!(!hud(&object("Huddle Chair", 0), None), "not inside a word");
        assert!(!hud(&object("Sofa", 0), None));
        let shirt = InvItem {
            name: "HUD Tee".into(),
            asset_type: model::AT_CLOTHING,
            flags: u32::from(wt::SHIRT),
            ..Default::default()
        };
        assert!(!hud(&shirt, None), "only an object is a HUD");
    }

    #[test]
    fn the_kind_badge_names_a_hud_or_an_alpha() {
        assert_eq!(kind_of(&object("Lara HUD", 0), None), Some(Badge::Hud));
        let alpha = InvItem {
            asset_type: model::AT_CLOTHING,
            flags: u32::from(wt::ALPHA),
            ..Default::default()
        };
        assert_eq!(kind_of(&alpha, None), Some(Badge::Alpha));
        let jacket = InvItem {
            asset_type: model::AT_CLOTHING,
            flags: u32::from(wt::JACKET),
            ..Default::default()
        };
        assert_eq!(kind_of(&jacket, None), None);
        assert_eq!(kind_of(&object("Boots", 7), None), None);
    }

    #[test]
    fn the_rights_badges_follow_the_rights_the_agent_holds() {
        use crate::world::inventory::actions::{COPY, MODIFY, TRANSFER};
        let agent = Uuid::from_u128(1);
        let inv = Inventory {
            owner: agent,
            ..Default::default()
        };
        let item = |owner: u128, group_owned: bool, owner_mask: u32, everyone_mask: u32| InvItem {
            owner: Uuid::from_u128(owner),
            group_owned,
            owner_mask,
            everyone_mask,
            ..object("Boots", 7)
        };
        assert_eq!(
            kept_rights(&inv, &item(1, false, COPY | MODIFY | TRANSFER, 0)),
            (false, false),
            "full"
        );
        assert_eq!(kept_rights(&inv, &item(1, false, COPY | TRANSFER, 0)), (false, true), "no modify");
        assert_eq!(kept_rights(&inv, &item(1, false, MODIFY | TRANSFER, 0)), (true, false), "no copy");
        assert_eq!(
            kept_rights(&inv, &item(1, false, COPY | MODIFY, 0)),
            (false, false),
            "no transfer is no badge"
        );
        // a group's item and someone else's (the Library's account too)
        // give the agent what they give everyone
        assert_eq!(
            kept_rights(&inv, &item(9, true, COPY | MODIFY | TRANSFER, COPY)),
            (false, true),
            "group-owned"
        );
        assert_eq!(
            kept_rights(&inv, &item(9, false, COPY | MODIFY | TRANSFER, 0)),
            (true, true),
            "someone else's"
        );
        assert_eq!(
            kept_rights(&inv, &item(7, false, COPY | MODIFY | TRANSFER, COPY | MODIFY | TRANSFER)),
            (false, false),
            "a Library item"
        );
    }

    #[test]
    fn the_card_size_is_left_out_of_the_file_at_its_default() {
        use crate::world::outfit_studio::View as Settings;
        let text = serde_json::to_string(&Settings::default()).expect("json");
        assert!(!text.contains("card_size"), "{text}");
        let large = Settings {
            card_size: CardSize::Large,
            ..Default::default()
        };
        let text = serde_json::to_string(&large).expect("json");
        assert!(text.contains(r#""card_size":"large""#), "{text}");
        let back: Settings = serde_json::from_str(&text).expect("parse");
        assert_eq!(back.card_size, CardSize::Large);
        let older: Settings = serde_json::from_str(r#"{"sort":"name"}"#).expect("parse");
        assert_eq!(older.card_size, CardSize::Medium);
    }
}
