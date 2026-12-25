//! The footer of the Outfit Studio, the row under its three columns that
//! answers every change. What the last change did, or why a drop did
//! nothing, shows as a pill with its icon (a check, or a warning in the
//! warning colour) and fades once it has had time to be read; it stays in
//! full view while the pointer rests on it or while the change is still on
//! its way, its icon then a spinner. A wear started outside the Studio shows
//! a spinner with "Putting on…"; with nothing to say, the hint of how the
//! Studio works, behind a bulb where the pills have their icon, so that the
//! row reads the same whatever it shows. The objects of the last wear that
//! never arrived (`world::outfit_studio::follow`) sit at the row's right
//! end as one compact warning, their names on hover, with Try again and a
//! cross that hides it. Aurora's own, like the window.

use super::*;

/// The footer's row: one height whatever it shows, so that the columns
/// above never jump when a warning comes or goes.
const LINE: f32 = 28.0;
/// The message pill, inside the row.
const PILL: f32 = 24.0;
/// The side of the icons and the spinner.
const GLYPH: f32 = 14.0;
/// Room inside a pill, on each side of its content, and between its icon
/// and its text.
const PAD: f32 = 9.0;
const GAP: f32 = 6.0;
/// The hint's text, a little smaller than a message's: it is the row's
/// quiet state.
const HINT_SIZE: f32 = 12.0;
/// The widest the count of the missing objects gets before its ellipsis.
const MISSING_TEXT: f32 = 240.0;
/// The side of the cross that hides the missing objects (`widgets::icon_button`).
const CROSS: f32 = 20.0;
/// Seconds a new message takes to come in, and a read one to go.
const FADE_IN: f64 = 0.18;
const FADE_OUT: f64 = 0.8;

/// What the footer last showed, kept between frames.
#[derive(Default)]
pub(super) struct Status {
    /// Bumped by `State::say`: the same words said again come in again.
    said: u64,
    /// The `said` and the text of the message on show, to tell a new one
    /// (the app also writes `State::message` itself, every frame for the
    /// outfit's errors).
    seen: u64,
    text: String,
    /// When the message came, and when it was last kept in full view (the
    /// pointer on it, its change still on its way), in egui's input time.
    born: f64,
    kept: f64,
    /// The missing objects the user hid: the app lists them again each
    /// frame for as long as the wear is followed (`follow::Step::GiveUp`).
    hidden: Vec<Uuid>,
}

impl Status {
    /// A message was said, maybe the same words as the last one.
    pub(super) fn said(&mut self) {
        self.said = self.said.wrapping_add(1);
    }
}

/// The height `show()` keeps under the columns for the footer: its row and
/// the spacing above it, a few points spare. The same with or without the
/// missing objects, which share the row.
pub(super) fn footer_height(_st: &State) -> f32 {
    LINE + 8.0
}

/// The row: the missing objects at its right end, the message, the spinner
/// or the hint in the room left of them.
pub(super) fn line(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LINE), Sense::hover());
    let now = ui.input(|i| i.time);
    let right = missing(ui, p, view, st, out, row);
    let room = Rect::from_min_max(row.min, pos2((right - 12.0).max(row.left()), row.max.y));
    message(ui, p, view, st, room, now);
}

/// How long a message stays in full view: the time to read it, longer for a
/// warning, which says what to do instead.
fn shown_for(text: &str, warn: bool) -> f64 {
    let read = (1.5 + text.chars().count() as f64 / 18.0).clamp(4.0, 10.0);
    if warn { read + 4.0 } else { read }
}

/// The message's opacity at `now`: coming in from `born`, in full view until
/// `shown` seconds after it was last kept, then going.
fn opacity(now: f64, born: f64, kept: f64, shown: f64) -> f32 {
    let coming = ((now - born) / FADE_IN).clamp(0.0, 1.0);
    let going = (1.0 - (now - kept - shown) / FADE_OUT).clamp(0.0, 1.0);
    coming.min(going) as f32
}

/// Seconds until the message's opacity changes: none once it is gone, zero
/// while it fades (a frame each), else the time it still has in full view.
fn next_change(now: f64, born: f64, kept: f64, shown: f64) -> Option<f64> {
    let fades = kept + shown;
    if now < born + FADE_IN {
        Some(0.0)
    } else if now < fades {
        Some(fades - now)
    } else if now < fades + FADE_OUT {
        Some(0.0)
    } else {
        None
    }
}

/// The message as a pill at the left of `room`, its whole text on hover when
/// cut; under it, as it fades, the spinner of a wear still on its way or the
/// hint.
fn message(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, room: Rect, now: f64) {
    // busy too until the inventory is first read, when nothing is on its way
    let busy = (view.busy && st.reading.is_some()) || st.queued.is_some();
    let warn = st.warn;
    let status = &mut st.status;
    if status.seen != status.said || status.text != st.message {
        status.seen = status.said;
        status.text.clone_from(&st.message);
        status.born = now;
        status.kept = now;
    }
    let shown = shown_for(&status.text, warn);
    let mut alpha = if status.text.is_empty() {
        0.0
    } else {
        opacity(now, status.born, status.kept, shown)
    };
    // a change on its way keeps its words in view; words already gone do
    // not come back for a wear started elsewhere
    if busy && alpha > 0.0 {
        status.kept = now;
        alpha = opacity(now, status.born, status.kept, shown);
    }
    if !status.text.is_empty()
        && let Some(wait) = next_change(now, status.born, status.kept, shown)
    {
        ui.ctx().request_repaint_after_secs(wait as f32);
    }
    let rest = 1.0 - alpha;
    if rest > 0.0 {
        if busy {
            let label = aurora_i18n::tr!("outfit-studio-busy");
            pill(ui, p, room, Glyph::Spinner, label, p.raised.gamma_multiply(rest), None, rest);
        } else {
            let hint = aurora_i18n::tr!("outfit-studio-hint-places");
            let font = egui::FontId::proportional(HINT_SIZE);
            // the bulb and the text where a pill has its icon and its text
            let bulb = Rect::from_center_size(pos2(room.left() + PAD + GLYPH / 2.0, room.center().y), Vec2::splat(GLYPH));
            paint_glyph(ui, "bulb-filled", bulb, p.muted_dim.gamma_multiply(rest));
            let left = pos2(bulb.right() + GAP, room.center().y);
            let width = room.right() - left.x;
            if width > 0.0 && widgets::paint_elided(ui, hint, left, width, font, p.muted.gamma_multiply(rest)) {
                ui.interact(room, ui.scope_id().with("outfit_studio_hint"), Sense::hover())
                    .on_hover_text(hint);
            }
        }
    }
    if alpha <= 0.0 {
        return;
    }
    let (glyph, fill, stroke) = if warn {
        (
            Glyph::Icon("alert-triangle-filled", p.warn),
            p.warn.gamma_multiply(0.16 * alpha),
            Some(egui::Stroke::new(1.0, p.warn.gamma_multiply(0.6 * alpha))),
        )
    } else if busy {
        (Glyph::Spinner, p.raised.gamma_multiply(alpha), None)
    } else {
        (Glyph::Icon("circle-check-filled", p.success), p.raised.gamma_multiply(alpha), None)
    };
    let (rect, cut) = pill(ui, p, room, glyph, &status.text, fill, stroke, alpha);
    let resp = ui.interact(rect, ui.scope_id().with("outfit_studio_status"), Sense::hover());
    if resp.hovered() {
        status.kept = now;
    }
    if cut {
        resp.on_hover_text(status.text.as_str());
    }
}

/// What a pill shows before its text.
#[derive(Clone, Copy)]
enum Glyph {
    Icon(&'static str, egui::Color32),
    Spinner,
}

/// A pill at the left of `room`, as wide as its icon and text, at most the
/// room; everything in it at `alpha`. Returns its rect and whether the text
/// was cut.
#[allow(clippy::too_many_arguments)]
fn pill(
    ui: &egui::Ui,
    p: &Palette,
    room: Rect,
    glyph: Glyph,
    text: &str,
    fill: egui::Color32,
    stroke: Option<egui::Stroke>,
    alpha: f32,
) -> (Rect, bool) {
    let font = egui::FontId::proportional(12.5);
    let lead = PAD + GLYPH + GAP;
    let text_width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
        .size()
        .x;
    let width = (lead + text_width + PAD + 2.0).min(room.width());
    let rect = Rect::from_min_size(pos2(room.left(), room.center().y - PILL / 2.0), Vec2::new(width, PILL));
    let radius = ui.visuals().window_corner_radius;
    ui.painter().rect_filled(rect, radius, fill);
    if let Some(stroke) = stroke {
        ui.painter().rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
    }
    let icon = Rect::from_center_size(pos2(rect.left() + PAD + GLYPH / 2.0, rect.center().y), Vec2::splat(GLYPH));
    match glyph {
        Glyph::Icon(name, color) => paint_glyph(ui, name, icon, color.gamma_multiply(alpha)),
        // a little larger: the spinner's ring is drawn 2 points inside its rect
        Glyph::Spinner => egui::Spinner::new()
            .color(p.violet_light.gamma_multiply(alpha))
            .paint_at(ui, icon.expand(2.0)),
    }
    let room_for_text = (rect.right() - PAD - rect.left() - lead).max(0.0);
    let cut = widgets::paint_elided(
        ui,
        text,
        pos2(rect.left() + lead, rect.center().y),
        room_for_text,
        font,
        p.ink.gamma_multiply(alpha),
    );
    (rect, cut)
}

/// The objects of the last wear that never arrived, at the right end of
/// `row`: a warning with their count, their names on hover, Try again and a
/// cross that hides it until the next wear misses something else. Returns
/// where it starts: the row's right end when there is nothing to show.
fn missing(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, row: Rect) -> f32 {
    if st.missing.is_empty() {
        st.status.hidden.clear();
        return row.right();
    }
    if st.missing.iter().all(|id| st.status.hidden.contains(id)) {
        return row.right();
    }
    let count = st.missing.len();
    let text = aurora_i18n::tr!("outfit-studio-missing-short", count = count);
    let again_label = aurora_i18n::tr!("outfit-studio-try-again");
    let again_width = widgets::action_button_fit(ui, "refresh", again_label);
    let font = egui::FontId::proportional(12.0);
    let fixed = PAD + GLYPH + GAP + 10.0 + again_width + 4.0 + CROSS + 4.0;
    let text_width = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), egui::Color32::PLACEHOLDER)
        .size()
        .x
        .min(MISSING_TEXT)
        .min((row.width() * 0.6 - fixed).max(0.0));
    let frame = Rect::from_min_max(pos2(row.right() - fixed - text_width, row.top()), row.max);
    let radius = ui.visuals().window_corner_radius;
    ui.painter().rect_filled(frame, radius, p.warn.gamma_multiply(0.16));
    ui.painter().rect_stroke(
        frame,
        radius,
        egui::Stroke::new(1.0, p.warn.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    let cy = frame.center().y;
    let icon = Rect::from_center_size(pos2(frame.left() + PAD + GLYPH / 2.0, cy), Vec2::splat(GLYPH));
    paint_glyph(ui, "alert-triangle-filled", icon, p.warn);
    let text_left = icon.right() + GAP;
    widgets::paint_elided(ui, &text, pos2(text_left, cy), text_width, font, p.ink);
    // the names, never cut, in the tooltip of the warning's icon and text
    let words = Rect::from_min_max(pos2(frame.left(), frame.top()), pos2(text_left + text_width, frame.bottom()));
    ui.interact(words, ui.scope_id().with("outfit_studio_missing"), Sense::hover())
        .on_hover_ui(|ui| {
            ui.label(RichText::new(&text).strong().color(p.ink));
            for id in &st.missing {
                let name = view.name(*id);
                if !name.is_empty() {
                    ui.label(RichText::new(name).color(p.ink));
                }
            }
        });
    let again_rect = Rect::from_min_size(pos2(text_left + text_width + 10.0, cy - 11.0), Vec2::new(again_width, 22.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(again_rect).id_salt("outfit_studio_try_again"));
    let again = widgets::action_button_if(
        &mut child,
        p,
        "refresh",
        again_label,
        widgets::ActionKind::Flat,
        again_rect.size(),
        !view.busy,
    )
    .on_hover_text(aurora_i18n::tr!("outfit-studio-try-again-tip"))
    .clicked();
    let cross = Rect::from_center_size(pos2(frame.right() - 4.0 - CROSS / 2.0, cy), Vec2::splat(CROSS));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cross).id_salt("outfit_studio_missing_hide"));
    let hide = widgets::icon_button(&mut child, p, "x", aurora_i18n::tr!("outfit-studio-missing-dismiss"), true);
    if again && !view.busy {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-retrying", count = count), false));
        st.missing.clear();
        out.requests.push(Request::RetryMissing);
    } else if hide {
        st.status.hidden.clone_from(&st.missing);
    }
    frame.left()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_message_comes_in_stays_then_fades() {
        let (born, shown) = (10.0, 4.0);
        assert!(near(opacity(born, born, born, shown), 0.0), "not there the frame it is said");
        assert!(near(opacity(born + FADE_IN / 2.0, born, born, shown), 0.5), "coming in");
        assert!(near(opacity(born + FADE_IN, born, born, shown), 1.0), "in full view");
        assert!(near(opacity(born + shown - 0.01, born, born, shown), 1.0), "still in full view");
        assert!(near(opacity(born + shown + FADE_OUT / 2.0, born, born, shown), 0.5), "going");
        assert!(near(opacity(born + shown + FADE_OUT, born, born, shown), 0.0), "gone");
        assert!(near(opacity(born + 60.0, born, born, shown), 0.0), "stays gone");
    }

    #[test]
    fn a_message_kept_in_view_fades_from_when_it_was_last_kept() {
        let (born, kept, shown) = (10.0, 30.0, 4.0);
        assert!(near(opacity(33.0, born, kept, shown), 1.0), "kept, it does not come in again");
        assert!(near(opacity(kept + shown + FADE_OUT / 2.0, born, kept, shown), 0.5));
        assert!(near(opacity(kept + shown + FADE_OUT, born, kept, shown), 0.0));
    }

    #[test]
    fn a_longer_message_and_a_warning_stay_longer() {
        let short = shown_for("Hair is on.", false);
        let long = shown_for(&"word ".repeat(30), false);
        assert!((4.0..=10.0).contains(&short));
        assert!(long > short);
        assert!(shown_for(&"word ".repeat(300), false) <= 10.0, "never stays for good");
        assert!(shown_for("Hair is on.", true) > short, "a warning has more time");
    }

    #[test]
    fn the_footer_repaints_only_while_the_message_changes() {
        let (born, shown) = (10.0, 4.0);
        assert_eq!(next_change(born, born, born, shown), Some(0.0), "coming in: every frame");
        let wait = next_change(born + 1.0, born, born, shown).expect("in full view");
        assert!((wait - 3.0).abs() < 1e-9, "wakes up when it starts to fade");
        assert_eq!(next_change(born + shown + 0.1, born, born, shown), Some(0.0), "going: every frame");
        assert_eq!(next_change(born + shown + FADE_OUT, born, born, shown), None, "gone: nothing to do");
    }

    #[test]
    fn the_same_words_said_again_count_as_new() {
        let mut status = Status::default();
        status.said();
        status.said();
        assert_eq!(status.said, 2);
        status.said = u64::MAX;
        status.said();
        assert_eq!(status.said, 0, "wraps instead of overflowing");
    }
}
