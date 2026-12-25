//! How the Studio's columns share the window: the wardrobe takes about a
//! quarter of the width, the side panel (alphas, HUDs, history) about a
//! sixth, the look all the rest, so that a larger window shows larger
//! cards and a larger look instead of a look alone that widens. Under
//! `FOLD` the side panel folds into a rail of its sections' icons, each of
//! which opens its section over the look's right edge: at the least window
//! the look still has more than half the width. Each column is laid on a
//! rect of its own: what one draws past its edges is cut there and never
//! widens the window (a resizable egui window grows to what its content
//! asks). Aurora's own.

use super::*;
use egui::{Align, Layout, UiBuilder};

/// The window as it opens. The floater fits it to the room the bars leave
/// (`layout::work_area`), so a 1366 × 768 screen opens it a little lower.
pub(super) const DEFAULT_SIZE: Vec2 = Vec2::new(1280.0, 760.0);
/// The least window: the wardrobe's least width, the rail, and a look of
/// two columns of places.
pub(super) const MIN_SIZE: Vec2 = Vec2::new(980.0, 560.0);

/// The wardrobe's share of the row, between `WARDROBE_WIDTH` and this.
const WARDROBE_SHARE: f32 = 0.27;
const WARDROBE_MAX: f32 = 520.0;
/// The wardrobe in a window smaller than `MIN_SIZE` (a screen with less
/// room than that), so that the look keeps `LOOK_MIN`.
const WARDROBE_FLOOR: f32 = 220.0;
/// The side panel's share of the row, between `SIDE_WIDTH` and this.
const SIDE_SHARE: f32 = 0.16;
const SIDE_MAX: f32 = 300.0;
/// A row narrower than this folds the side panel into the rail, so that
/// the look keeps about half the row or more at every width.
const FOLD: f32 = 1140.0;
/// The rail: one icon button and the count under it.
const RAIL: f32 = 36.0;
const RAIL_BUTTON: f32 = 30.0;
/// The folded panel as it opens: a little wider than the least side
/// panel, since it lies over the look instead of taking its room.
const SIDE_OPEN: f32 = 240.0;
/// The least look, kept in a window smaller than `MIN_SIZE`.
const LOOK_MIN: f32 = 300.0;
/// The room `widgets::divider` takes across its line.
const DIVIDER: f32 = 6.0;

/// Where each column of the row goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Split {
    pub wardrobe: Rect,
    pub look: Rect,
    /// The side panel, or the rail it is folded into.
    pub side: Rect,
    pub folded: bool,
    /// The lines between the columns.
    pub dividers: [Rect; 2],
}

impl Split {
    /// The columns of `row`, the room under the top bar; `spacing`: what
    /// egui leaves between two items of a row, on both sides of a divider.
    pub(super) fn of(row: Rect, spacing: f32) -> Self {
        let width = row.width();
        let gap = DIVIDER + 2.0 * spacing;
        let folded = width < FOLD;
        let side = if folded {
            RAIL
        } else {
            (width * SIDE_SHARE).clamp(SIDE_WIDTH, SIDE_MAX).floor()
        };
        let wardrobe = (width * WARDROBE_SHARE)
            .clamp(WARDROBE_WIDTH, WARDROBE_MAX)
            .min(width - side - 2.0 * gap - LOOK_MIN)
            .max(WARDROBE_FLOOR)
            .floor();
        let look = (width - wardrobe - side - 2.0 * gap).max(0.0).floor();
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, row.top()), Vec2::new(w, row.height()));
        let wardrobe = at(row.left(), wardrobe);
        let first = at(wardrobe.right() + spacing, DIVIDER);
        let look = at(first.right() + spacing, look);
        let second = at(look.right() + spacing, DIVIDER);
        let side = at(second.right() + spacing, side);
        Self {
            wardrobe,
            look,
            side,
            folded,
            dividers: [first, second],
        }
    }
}

/// A column's own `Ui` on `rect`, top-down like `ui.vertical`, its size held
/// to the rect (`intro::card` covers the column's `min_rect`); what it draws
/// past its edges is cut beyond the spacing, before the next column.
pub(super) fn column(ui: &mut egui::Ui, salt: &str, rect: Rect, align: Align) -> egui::Ui {
    let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect).layout(Layout::top_down(align)));
    child.set_width(rect.width());
    child.set_height(rect.height());
    let margin = ui.spacing().item_spacing.x;
    child.set_clip_rect(rect.expand2(Vec2::new(margin, 4.0)).intersect(ui.clip_rect()));
    child
}

/// The line between two columns: `widgets::divider` on its own rect.
pub(super) fn divider(ui: &mut egui::Ui, p: &Palette, rect: Rect) {
    let mut line = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Min)));
    widgets::divider(&mut line, p);
}

/// What a click on the rail leaves open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    /// The panel beside the rail.
    open: bool,
    /// Its section.
    tab: side::Section,
    /// The section open large over the look instead (`side_big`).
    big: Option<side::Section>,
}

impl Shown {
    /// The section that shows now, marked on the rail.
    fn section(self) -> Option<side::Section> {
        self.big.or(self.open.then_some(self.tab))
    }

    /// After a click on the icon of `pressed`: the section that shows
    /// closes, another one takes its place where it stands, large over the
    /// look or beside the rail.
    fn press(self, pressed: side::Section) -> Self {
        if self.section() == Some(pressed) {
            return Self {
                open: false,
                big: None,
                ..self
            };
        }
        match self.big {
            Some(_) => Self {
                big: Some(pressed),
                ..self
            },
            None => Self {
                open: true,
                tab: pressed,
                big: None,
            },
        }
    }
}

/// The side panel folded: a toggle, then the panel's sections as icons,
/// each with how many things it holds (`side::counts`). An icon opens its
/// section beside the rail, over the look's right edge and as tall as the
/// columns, the others behind its tabs (`side::tabbed`); the open one is
/// lit, and a click on it closes it. The toggle opens the last one shown. A
/// click outside the panel, or Escape, closes it as a menu closes. Closed,
/// the panel is not drawn.
pub(super) fn rail(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect) {
    sets::update(ui, view, st);
    let counts = side::counts(view, st);
    let was = Shown {
        open: st.side_open,
        tab: st.side.tab,
        big: st.side.big,
    };
    let now = was.section();
    let mut pressed = None;
    let mut strip = column(ui, "outfit_studio_side_rail", rect, Align::Center);
    let (icon, tip) = if now.is_some() {
        ("layout-sidebar-right-collapse-filled", aurora_i18n::tr!("outfit-studio-side-hide"))
    } else {
        ("layout-sidebar-right-expand-filled", aurora_i18n::tr!("outfit-studio-side-show"))
    };
    if widgets::icon_toggle_sized(&mut strip, p, icon, tip, now.is_some(), RAIL_BUTTON) {
        pressed = Some(now.unwrap_or(was.tab));
    }
    strip.add_space(10.0);
    for (section, count) in side::Section::ALL.into_iter().zip(counts) {
        let said = format!("{} · {count}", section.title());
        if widgets::icon_toggle_sized(&mut strip, p, section.icon(), &said, now == Some(section), RAIL_BUTTON) {
            pressed = Some(section);
        }
        let color = if count == 0 { p.muted_dim } else { p.muted };
        strip.label(RichText::new(count.to_string()).size(10.5).color(color));
        strip.add_space(6.0);
    }
    let after = pressed.map_or(was, |section| was.press(section));
    st.side.tab = after.tab;
    st.side.big = after.big;
    let mut open = after.open && after.big.is_none();
    // another section picked while the panel is open: the popup takes that
    // click for one outside it and closes, so it is opened again below
    let kept = open && pressed.is_some();
    // Escape closes the panel and nothing else: taken here, before the
    // window's shortcuts (`keys::run`) would also close an opened place
    if open && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        open = false;
    }
    // the rail's own click toggles it before the popup looks at that
    // click: a click on the rail while it is open closes it, and only once
    egui::Popup::new(egui::Id::unique("outfit_studio_side_popup"), ui.ctx().clone(), rect, ui.layer_id())
        .open_bool(&mut open)
        .align(egui::RectAlign::LEFT_START)
        .align_alternatives(&[])
        .gap(4.0)
        .frame(egui::Frame::NONE)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            widgets::overlay(ui, p, egui::Margin::same(10), |ui| {
                // the overlay's margins and border around the panel
                ui.set_width(SIDE_OPEN);
                ui.set_height((rect.height() - 22.0).max(120.0));
                side::tabbed(ui, p, view, st, out);
            });
        });
    // a section opened large from the panel takes over from it
    st.side_open = (open || kept) && st.side.big.is_none();
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: f32 = 8.0;

    fn split(width: f32) -> Split {
        Split::of(Rect::from_min_size(pos2(10.0, 80.0), Vec2::new(width, 500.0)), SPACING)
    }

    /// The columns left to right, apart, inside the row, all as tall as it.
    fn assert_laid(s: &Split, width: f32) {
        let order = [s.wardrobe, s.dividers[0], s.look, s.dividers[1], s.side];
        for pair in order.windows(2) {
            assert!(pair[0].right() + SPACING <= pair[1].left() + 0.01, "{width}: {pair:?}");
        }
        assert_eq!(s.wardrobe.left(), 10.0);
        assert!(s.side.right() <= 10.0 + width + 0.01, "{width}: {:?}", s.side);
        for rect in order {
            assert_eq!((rect.top(), rect.height()), (80.0, 500.0), "{width}");
            assert!(rect.width() >= 0.0);
        }
    }

    #[test]
    fn the_columns_share_the_window_at_the_usual_sizes() {
        // the window as it opens, the old default kept by a user, a 1920 ×
        // 1080 screen at 125 % maximised, and the same at 100 %
        for width in [1260.0, 1150.0, 1510.0, 1895.0] {
            let s = split(width);
            assert_laid(&s, width);
            assert!(!s.folded, "{width}");
            assert!(
                (WARDROBE_WIDTH..=WARDROBE_MAX).contains(&s.wardrobe.width()),
                "{width}: {:?}",
                s.wardrobe
            );
            assert!((SIDE_WIDTH..=SIDE_MAX).contains(&s.side.width()), "{width}: {:?}", s.side);
            assert!(s.look.width() >= 560.0, "{width}: {:?}", s.look);
        }
        let s = split(1895.0);
        assert_eq!((s.wardrobe.width(), s.side.width()), (511.0, 300.0));
        assert!(s.look.width() > 1000.0, "{:?}", s.look);
        let s = split(1510.0);
        assert_eq!((s.wardrobe.width(), s.side.width()), (407.0, 241.0));
    }

    #[test]
    fn a_narrow_window_folds_the_side_panel_into_the_rail() {
        assert!(split(FOLD - 1.0).folded);
        assert!(!split(FOLD).folded);
        // the least window: nothing past the row, and the look keeps more
        // than half of it
        let s = split(MIN_SIZE.x - 20.0);
        assert_laid(&s, MIN_SIZE.x - 20.0);
        assert!(s.folded);
        assert_eq!((s.wardrobe.width(), s.side.width()), (WARDROBE_WIDTH, RAIL));
        assert!(s.look.width() > 540.0, "{:?}", s.look);
    }

    #[test]
    fn each_icon_of_the_rail_opens_its_section_and_closes_the_open_one() {
        use side::Section;
        let closed = Shown {
            open: false,
            tab: Section::Huds,
            big: None,
        };
        assert_eq!(closed.section(), None, "nothing marked while the panel is closed");
        let history = closed.press(Section::History);
        assert_eq!((history.open, history.section()), (true, Some(Section::History)));
        // another icon: that section, in the same panel
        let pieces = history.press(Section::GoesWith);
        assert_eq!((pieces.open, pieces.section()), (true, Some(Section::GoesWith)));
        // the open one: closed, and remembered for the toggle
        let shut = pieces.press(Section::GoesWith);
        assert_eq!((shut.section(), shut.tab), (None, Section::GoesWith));
    }

    #[test]
    fn the_rail_drives_the_large_view_while_it_is_open() {
        use side::Section;
        let large = Shown {
            open: false,
            tab: Section::Alphas,
            big: Some(Section::History),
        };
        assert_eq!(large.section(), Some(Section::History));
        let huds = large.press(Section::Huds);
        assert_eq!((huds.big, huds.open), (Some(Section::Huds), false), "large too, no panel over it");
        let shut = huds.press(Section::Huds);
        assert_eq!((shut.big, shut.open, shut.section()), (None, false, None));
    }

    #[test]
    fn the_rail_holds_its_icons_in_the_least_window() {
        // the toggle and the room under it, then each section's icon, its
        // count and the room under it, with egui's 6 points between them
        let section = RAIL_BUTTON + 6.0 + 14.0 + 6.0 + 6.0;
        let tall = RAIL_BUTTON + 6.0 + 10.0 + side::Section::ALL.len() as f32 * section;
        assert!(tall < MIN_SIZE.y - 140.0, "{tall}");
    }

    #[test]
    fn a_window_smaller_than_the_least_narrows_the_wardrobe_before_the_look() {
        let s = split(660.0);
        assert_laid(&s, 660.0);
        assert!(
            s.wardrobe.width() < WARDROBE_WIDTH && s.wardrobe.width() >= WARDROBE_FLOOR,
            "{:?}",
            s.wardrobe
        );
        assert!(s.look.width() >= LOOK_MIN, "{:?}", s.look);
        // and an absurd one still lays out, the look empty
        let s = split(200.0);
        assert_eq!(s.wardrobe.width(), WARDROBE_FLOOR);
        assert_eq!(s.look.width(), 0.0);
    }

    #[test]
    fn a_wider_window_never_narrows_a_column() {
        let mut last = split(800.0);
        for width in 801u16..=2600 {
            let width = f32::from(width);
            let s = split(width);
            assert_laid(&s, width);
            assert!(s.wardrobe.width() >= last.wardrobe.width(), "{width}");
            // the look loses a point when both other columns gain one
            if s.folded == last.folded {
                assert!(s.side.width() >= last.side.width(), "{width}");
                assert!(s.look.width() + 1.0 >= last.look.width(), "{width}");
            }
            last = s;
        }
        assert_eq!(last.wardrobe.width(), WARDROBE_MAX);
        assert_eq!(last.side.width(), SIDE_MAX);
    }
}
