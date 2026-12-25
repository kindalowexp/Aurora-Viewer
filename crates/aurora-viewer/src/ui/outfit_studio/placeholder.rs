//! The square an item without a picture shows, wherever the Studio would
//! show its picture (the look's places, the wardrobe's cards, the looks,
//! the opened place, the spotlight): a calm raised face lit from above, the
//! icon a word of its name or its kind gives it in a muted tint of the
//! inventory's colour (`item_glyph`), and the brand its name starts with, in capitals. Many
//! creators give their products no picture, and a bright icon alone on a
//! dark square said neither what the item is nor whose; the brand is what
//! residents know their things by. The brand breaks only at its spaces
//! (`cards::word_rows`): a word too long for the square is cut with "…",
//! never split over two lines.
//!
//! Only the name's own words are shown: nothing is looked up or stored.

use super::*;

/// Under this side the square shows the icon alone: a brand would be too
/// small to read. The look's smallest pictures (`THUMB`) still name theirs.
const TEXT_FROM: f32 = 40.0;
/// From this side on the brand takes two lines; under it, one.
const TWO_LINES_FROM: f32 = 64.0;
/// From this side on (the spotlight), the rest of the name follows the
/// brand; the cards and the preview write the whole name beside the square.
const PRODUCT_FROM: f32 = 240.0;
/// The smallest size the brand shrinks to for its longest word to fit on a
/// line; past it, the word is cut with an ellipsis.
const MIN_SIZE: f32 = 8.0;
/// At most this many words of the name make the brand.
const BRAND_WORDS: usize = 4;
/// How far the colour of the item's kind tints the face, and how far the
/// face calms the icon.
const TINT: f32 = 0.07;
const CALM: f32 = 0.35;
/// How far the face darkens towards the theme's field from top to bottom.
const FALL: f32 = 0.4;

/// Fills `rect` (a square) for the item `name` that has no picture; `glyph`,
/// the icon of its kind and its colour (`item_glyph`).
pub(super) fn paint(ui: &egui::Ui, p: &Palette, rect: Rect, name: &str, glyph: (&str, egui::Color32)) {
    let side = rect.width().min(rect.height());
    if side < 1.0 {
        return;
    }
    let painter = ui.painter_at(rect);
    let face = p.raised.lerp_to_gamma(glyph.1, TINT);
    surface(ui, &painter, rect, face, face.lerp_to_gamma(p.field, FALL));
    let calm = glyph.1.lerp_to_gamma(face, CALM);
    // what the square shows stays centred, moved down out of the strip the
    // badges take along its top (`cards::badges`) as far as the square lets
    let strip = super::cards::badge_strip(side);
    let tag = if side >= TEXT_FROM { brand(name) } else { String::new() };
    if tag.is_empty() {
        let icon = side * 0.4;
        let y = rect
            .center()
            .y
            .max(rect.top() + strip + icon / 2.0)
            .min(rect.bottom() - icon / 2.0 - 2.0);
        paint_glyph(
            ui,
            glyph.0,
            Rect::from_center_size(pos2(rect.center().x, y), Vec2::splat(icon)),
            calm,
        );
        return;
    }
    let pad = (side * 0.09).max(4.0);
    let width = side - 2.0 * pad;
    let family = crate::ui::fonts::semibold(ui.ctx());
    // the longest word on one line: the brand shrinks for it rather than
    // break it ("DAYDREAM" on a small card)
    let size = (side * 0.105).clamp(9.0, 28.0);
    let longest = tag.split(' ').max_by_key(|w| w.chars().count()).unwrap_or_default();
    let measured = painter
        .layout_job(label(
            longest,
            egui::FontId::new(size, family.clone()),
            size * 0.06,
            p.muted,
            f32::INFINITY,
            1,
        ))
        .size()
        .x;
    let size = if measured > width {
        (size * width / measured * 0.97).max(MIN_SIZE)
    } else {
        size
    };
    let lines = if side >= TWO_LINES_FROM { 2 } else { 1 };
    let brand_text = rows(&painter, &tag, egui::FontId::new(size, family), size * 0.06, p.muted, width, lines);
    let rest = if side >= PRODUCT_FROM { product(name) } else { "" };
    let product_text = (!rest.is_empty()).then(|| {
        let font = egui::FontId::proportional((side * 0.042).clamp(11.0, 16.0));
        rows(&painter, rest, font, 0.0, p.muted_dim, width, 2)
    });
    let icon = (side * 0.32).min(132.0);
    let gap = (side * 0.06).min(18.0);
    let product_gap = (side * 0.025).min(10.0);
    let brand_height = brand_text.size().y;
    let height = icon + gap + brand_height + product_text.as_ref().map_or(0.0, |t| product_gap + t.size().y);
    let x = rect.center().x;
    let top = (rect.center().y - height / 2.0)
        .max(rect.top() + strip)
        .min(rect.bottom() - pad - height)
        .max(rect.top() + pad);
    paint_glyph(
        ui,
        glyph.0,
        Rect::from_center_size(pos2(x, top + icon / 2.0), Vec2::splat(icon)),
        calm,
    );
    let y = top + icon + gap;
    painter.galley(pos2(x, y), brand_text, p.muted);
    if let Some(t) = product_text {
        painter.galley(pos2(x, y + brand_height + product_gap), t, p.muted_dim);
    }
}

/// The square's face: `top` falling to `bottom`, with the corners of the
/// theme's buttons, like a picture's (`paint_cover`). The rounded ends are
/// one colour each and the straight middle carries the fall over them: the
/// corners keep egui's anti-aliasing, and over the theme's small radius the
/// step at the seam stays under a level of colour.
fn surface(ui: &egui::Ui, painter: &egui::Painter, rect: Rect, top: egui::Color32, bottom: egui::Color32) {
    let corners = ui.visuals().widgets.inactive.corner_radius;
    let height = rect.height();
    let radius = f32::from(corners.nw.max(corners.ne).max(corners.sw).max(corners.se)).min(height / 2.0);
    if radius < 0.5 {
        painter.add(egui::Shape::gradient_rect(rect, egui::Direction::TopDown, [top, bottom]));
        return;
    }
    let at = |y: f32| top.lerp_to_gamma(bottom, ((y - rect.top()) / height).clamp(0.0, 1.0));
    // tall enough for egui to keep the whole radius; what passes the
    // rounded end lies under the middle
    let cap = (2.0 * radius + 1.0).min(height);
    let upper = egui::CornerRadius { sw: 0, se: 0, ..corners };
    let lower = egui::CornerRadius { nw: 0, ne: 0, ..corners };
    painter.rect_filled(
        Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + cap)),
        upper,
        at(rect.top() + radius / 2.0),
    );
    painter.rect_filled(
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - cap), rect.max),
        lower,
        at(rect.bottom() - radius / 2.0),
    );
    let middle = Rect::from_min_max(pos2(rect.left(), rect.top() + radius), pos2(rect.right(), rect.bottom() - radius));
    if middle.height() > 0.0 {
        painter.add(egui::Shape::gradient_rect(
            middle,
            egui::Direction::TopDown,
            [at(middle.top()), at(middle.bottom())],
        ));
    }
}

/// A text of the square on `lines` rows of `width` at most, centred on the
/// x it is painted at: as it is when it fits on one line, else broken at
/// its spaces and cut with an ellipsis (`cards::rows_text`).
fn rows(
    painter: &egui::Painter,
    text: &str,
    font: egui::FontId,
    spacing: f32,
    color: egui::Color32,
    width: f32,
    lines: usize,
) -> Arc<egui::Galley> {
    let whole = painter.layout_job(label(text, font.clone(), spacing, color, f32::INFINITY, 1));
    if whole.size().x <= width {
        return whole;
    }
    let broken = super::cards::rows_text(painter, text, &font, spacing, whole.size().x, width, lines);
    painter.layout_job(label(&broken, font, spacing, color, f32::INFINITY, lines))
}

/// A text of the square, centred on the x it is painted at, cut
/// with an ellipsis after `rows` rows of `width`.
fn label(text: &str, font_id: egui::FontId, spacing: f32, color: egui::Color32, width: f32, rows: usize) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::text::TextFormat {
            font_id,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    job.halign = egui::Align::Center;
    job
}

/// Opening and closing marks of a brand tag at the start of a name:
/// "[PALACE] Lola Top", "{La Chimera} Dress", "(Sugary) Tee".
const TAGS: [(char, char); 6] = [('[', ']'), ('{', '}'), ('(', ')'), ('<', '>'), ('«', '»'), ('【', '】')];
/// Marks that end a brand when spaces stand around them: "VESNA - Alpha",
/// "Brand -- Item", "Garden / Corset" ("X-Ray", "AC/DC" are words). ':' and
/// '|' end it anywhere: "SOLENE: Autumn", ":: Marivelle :: Hair".
const DASHES: [char; 9] = ['-', '–', '—', '/', '~', '•', '·', '>', '»'];

/// The brand of an item, from its name: the tag that opens it ("[PALACE]
/// Lola Top" → "PALACE"), else what comes before its first separator
/// ("VESNA - Alpha - Eyes" → "VESNA"), else its first word; in capitals,
/// without the marks around it ("*NINI* Dress" → "NINI") nor the item's
/// number in its set ("#29 Tangerine - Garden" → "TANGERINE"). Empty when
/// the name has no letter or digit.
fn brand(name: &str) -> String {
    split(name).0
}

/// What the name says after its brand ("Lola Top - Black"), for the large
/// squares; empty when the brand is the whole name.
fn product(name: &str) -> &str {
    let (_, at) = split(name);
    name[at..]
        .trim_start_matches(|c: char| !c.is_alphanumeric() && !opens(c))
        .trim_end_matches(|c: char| !c.is_alphanumeric() && !closes(c))
}

/// The brand (see `brand`) and where the rest of the name starts in it.
fn split(name: &str) -> (String, usize) {
    let mut at = 0;
    while let Some((tag, after)) = leading_tag(name, at) {
        let tag = tag.trim_start_matches(|c: char| !c.is_alphanumeric());
        let words = words_of(&tag[..cut(tag).unwrap_or(tag.len())]);
        // an empty tag, or one that only numbers the item ("[12]"), is passed
        let number = words.len() == 1 && digits(words[0].0);
        if !words.is_empty() && !number {
            return (join(&words), after);
        }
        at = after;
    }
    let rest = &name[at..];
    let start = at + rest.len() - rest.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
    let s = &name[start..];
    if let Some(end) = cut(s) {
        let words = words_of(&s[..end]);
        if !words.is_empty() {
            let end = if words.len() > BRAND_WORDS { words[BRAND_WORDS - 1].1 } else { end };
            return (join(&words), start + end);
        }
    }
    let words = words_of(s);
    let Some(&(first, _)) = words.first() else {
        return (String::new(), name.len());
    };
    // one or two letters say little alone ("rT rustyThread")
    let take = if first.chars().count() <= 2 && words.len() > 1 { 2 } else { 1 };
    (join(&words[..take]), start + words[take - 1].1)
}

/// The tag in `TAGS` that opens `name[at..]`, past the marks before it
/// ("• [Brand]"): its inside, and where it ends in `name`.
fn leading_tag(name: &str, at: usize) -> Option<(&str, usize)> {
    let rest = &name[at..];
    let s = rest.trim_start_matches(|c: char| !c.is_alphanumeric() && !TAGS.iter().any(|&(o, _)| o == c));
    let open = s.chars().next()?;
    let &(_, close) = TAGS.iter().find(|&&(o, _)| o == open)?;
    let inner = &s[open.len_utf8()..];
    let end = inner.find(close)?;
    let start = at + (rest.len() - s.len()) + open.len_utf8();
    Some((&inner[..end], start + end + close.len_utf8()))
}

/// Where the brand ends in `s`: at a ':' or '|', or at a space that a run
/// of `DASHES` and then a space (or the end) follow.
fn cut(s: &str) -> Option<usize> {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    chars.iter().enumerate().find_map(|(i, &(at, c))| {
        if c == ':' || c == '|' {
            return Some(at);
        }
        if !c.is_whitespace() {
            return None;
        }
        let run = chars[i + 1..].iter().take_while(|&&(_, d)| DASHES.contains(&d)).count();
        let after = chars.get(i + 1 + run).map(|&(_, d)| d);
        (run > 0 && after.is_none_or(char::is_whitespace)).then_some(at)
    })
}

/// The words of `s` without the marks around them ("*NINI*" → "NINI"),
/// words of marks alone left out, each with where it ends in `s`; a number
/// that opens them ("#29 Tangerine") is the item's in its set, not part of
/// the brand, unless it is the only word.
fn words_of(s: &str) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices().chain(std::iter::once((s.len(), ' '))) {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(from)) => {
                let word = s[from..i].trim_matches(|m: char| !m.is_alphanumeric());
                if !word.is_empty() {
                    out.push((word, i));
                }
                start = None;
            }
            _ => {}
        }
    }
    while out.len() > 1 && digits(out[0].0) {
        out.remove(0);
    }
    out
}

fn join(words: &[(&str, usize)]) -> String {
    words
        .iter()
        .take(BRAND_WORDS)
        .map(|(w, _)| w.to_uppercase())
        .collect::<Vec<_>>()
        .join(" ")
}

fn digits(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
}

/// Marks the rest of a name may open or close with ("\"MORNING\" MUTED",
/// "Arm [Action HUD]"), kept when the separators around it are trimmed.
fn opens(c: char) -> bool {
    TAGS.iter().any(|&(o, _)| o == c) || matches!(c, '"' | '\'' | '“' | '‘' | '「')
}

fn closes(c: char) -> bool {
    TAGS.iter().any(|&(_, close)| close == c) || matches!(c, '"' | '\'' | '”' | '’' | '」')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brand_is_the_tag_that_opens_the_name() {
        assert_eq!(brand("[PALACE] Lola Top - Black"), "PALACE");
        assert_eq!(brand("{La Chimera} Dress"), "LA CHIMERA");
        assert_eq!(brand("(Sugary) Tee"), "SUGARY");
        assert_eq!(brand("[NOVA] Hud (2.1)"), "NOVA");
        assert_eq!(brand("  [ west end ] Boots"), "WEST END");
        assert_eq!(brand("• [.:Tm:.] Sneakers"), "TM", "marks before and inside the tag");
        assert_eq!(
            brand("[12] [Fennings] Necklace"),
            "FENNINGS",
            "a tag that only numbers the item is passed"
        );
        assert_eq!(brand("[] Hair"), "HAIR");
    }

    #[test]
    fn else_the_brand_is_what_comes_before_the_first_separator() {
        assert_eq!(brand("VESNA - Alpha - Eyes"), "VESNA");
        assert_eq!(brand("Melina Scalp Alpha - Size 08"), "MELINA SCALP ALPHA");
        assert_eq!(brand("#ARDEN X MIRELLE - Sneakers"), "ARDEN X MIRELLE");
        assert_eq!(brand(":: Marivelle :: Hair Lola"), "MARIVELLE");
        assert_eq!(brand("SOLENE: Autumn Lipstick"), "SOLENE");
        assert_eq!(brand("Brand|Item"), "BRAND");
        assert_eq!(brand("Brand -- Item"), "BRAND");
        assert_eq!(brand("Soie – Hair"), "SOIE");
        assert_eq!(brand("One Two Three Four Five - Red"), "ONE TWO THREE FOUR", "four words at most");
    }

    #[test]
    fn a_mark_inside_a_word_does_not_end_the_brand() {
        assert_eq!(brand("X-Ray Top"), "X-RAY");
        assert_eq!(brand("AC/DC Tee"), "AC/DC");
        assert_eq!(brand("-Belleza- Jake Body"), "BELLEZA");
    }

    #[test]
    fn else_the_brand_is_the_first_word() {
        assert_eq!(brand("ORLENA \"MORNING\" MUTED"), "ORLENA");
        assert_eq!(brand("Harmony Arm [Action HUD]"), "HARMONY");
        assert_eq!(brand("*NINI* Dress"), "NINI");
        assert_eq!(brand("rT rustyThread Boots"), "RT RUSTYTHREAD", "two letters take the next word");
        assert_eq!(brand("éclat robe"), "ÉCLAT");
        assert_eq!(brand("日本語 テスト"), "日本語");
    }

    #[test]
    fn the_number_of_the_item_in_its_set_is_no_brand() {
        assert_eq!(brand("#29 Tangerine - Garden / Corset"), "TANGERINE");
        assert_eq!(brand("#27 Tangerine Garden"), "TANGERINE");
        assert_eq!(brand("1234"), "1234", "a name that is only a number keeps it");
    }

    #[test]
    fn a_name_without_letters_or_digits_has_no_brand() {
        assert_eq!(brand(""), "");
        assert_eq!(brand("   "), "");
        assert_eq!(brand("--- ★ ---"), "");
    }

    #[test]
    fn the_product_is_what_follows_the_brand() {
        assert_eq!(product("[PALACE] Lola Top - Black"), "Lola Top - Black");
        assert_eq!(product("#29 Tangerine - Garden / Corset"), "Garden / Corset");
        assert_eq!(product(":: Marivelle :: Hair Lola ::"), "Hair Lola");
        assert_eq!(product("ORLENA \"MORNING\" MUTED"), "\"MORNING\" MUTED");
        assert_eq!(product("Harmony Arm [Action HUD]"), "Arm [Action HUD]");
        assert_eq!(product("VESNA"), "");
        assert_eq!(product(""), "");
    }
}
