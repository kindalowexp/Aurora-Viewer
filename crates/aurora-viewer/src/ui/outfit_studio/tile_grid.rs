//! How the pictures of one place of the look fill its tile (`tile`): the
//! largest square at which every piece the place holds shows, laid out in
//! the columns and rows that leave the least room empty, in the middle of
//! the tile; the pieces' names under the pictures once these are big enough
//! to carry one, broken only at their spaces (`cards::name_galley`), the
//! pictures apart where a name needs the room beside them (`spread`); a "+N"
//! cell only when even the smallest pictures cannot hold them all.

use super::*;

/// The room between two pictures, across and down.
const GAP: f32 = 6.0;
/// The largest side of a picture: a piece alone on a tall place stops there.
const MAX: f32 = 220.0;
/// The least side of a picture that carries its name on two lines, unless
/// the tile has the room for them anyway.
const NAMED: f32 = 96.0;
/// The least side of a picture that carries its name at all, on one line:
/// a small Shoes or Jewelry place still says what it holds.
const NAMED_ONE: f32 = 64.0;
/// What the pictures may give up to make room for the names: they stay at
/// least this share of the side they would have without them.
const NAMED_SHARE: f32 = 0.75;
/// How far apart the pictures go for their names, as a share of their side
/// (`Fit::spread`): they still read as one place's.
const SPREAD: f32 = 1.0;
/// The size of the names under the pictures.
pub(super) const NAME_SIZE: f32 = 11.0;
/// Between a picture and its name.
const NAME_GAP: f32 = 3.0;

/// The pictures of a place laid out in its tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fit {
    /// The side of each picture, in whole points.
    pub(super) side: f32,
    pub(super) cols: usize,
    /// The pictures shown, in the items' order; when fewer than the items,
    /// the cell after them is the "+N" cell that opens the place.
    pub(super) shown: usize,
    /// The lines of each piece's name under its picture: none, one or two.
    pub(super) name_lines: usize,
    /// The height of one line of a name.
    line: f32,
    /// The room between two pictures of a row.
    across: f32,
}

impl Fit {
    /// The height of a row: a picture and its name.
    fn row_height(&self) -> f32 {
        self.side + name_room(self.name_lines, self.line)
    }

    /// The same pictures further apart, as a body `width` wide allows, for
    /// names too long for the pictures' own width ("Orla Boots - Flat …"
    /// twice, for the left one and the right one).
    pub(super) fn spread(self, width: f32) -> Self {
        let share = (width + GAP) / self.cols.max(1) as f32;
        let across = (share - self.side).min(self.side * SPREAD).floor().max(GAP);
        Self { across, ..self }
    }

    /// The width of a name under its picture when the place, `width` wide,
    /// shows `count` pieces: all of it for a piece alone, else up to the
    /// names beside it.
    pub(super) fn name_width(&self, width: f32, count: usize) -> f32 {
        if count == 1 { width } else { self.side + self.across - GAP }
    }

    /// The cells drawn for `count` items: the pictures, and the "+N" cell
    /// when some are left out.
    pub(super) fn cells(&self, count: usize) -> usize {
        if self.shown < count { self.shown + 1 } else { self.shown }
    }

    /// The size of a block of `cells` cells, the names under them included.
    fn block(&self, cells: usize) -> Vec2 {
        let cols = self.cols.min(cells).max(1);
        let rows = cells.div_ceil(self.cols.max(1)).max(1);
        Vec2::new(
            cols as f32 * self.side + (cols - 1) as f32 * self.across,
            rows as f32 * self.row_height() + (rows - 1) as f32 * GAP,
        )
    }

    /// The top-left corner of a block of `cells` cells set in the middle of
    /// `body`, on whole points.
    pub(super) fn origin(&self, body: Rect, cells: usize) -> egui::Pos2 {
        let size = self.block(cells);
        pos2((body.center().x - size.x / 2.0).round(), (body.center().y - size.y / 2.0).round())
    }

    /// The picture of cell `i` of the block at `origin`, row by row.
    pub(super) fn cell(&self, origin: egui::Pos2, i: usize) -> Rect {
        let cols = self.cols.max(1);
        let (col, row) = (i % cols, i / cols);
        Rect::from_min_size(
            origin + Vec2::new(col as f32 * (self.side + self.across), row as f32 * (self.row_height() + GAP)),
            Vec2::splat(self.side),
        )
    }
}

/// The room a name of `lines` lines takes under its picture.
fn name_room(lines: usize, line: f32) -> f32 {
    if lines == 0 { 0.0 } else { NAME_GAP + lines as f32 * line }
}

/// The largest side at which `count` squares, each with `extra` points under
/// it, fit in `width` × `height`, no larger than `max`, with its columns.
/// Among the column counts within half a point of that side, the one that
/// leaves the fewest cells empty, then the fewest rows: eight pieces go in
/// two rows of four rather than five and three.
fn largest(width: f32, height: f32, count: usize, extra: f32, max: f32) -> (f32, usize) {
    let side = |cols: usize| {
        let rows = count.div_ceil(cols);
        let across = (width - (cols - 1) as f32 * GAP) / cols as f32;
        let down = (height - (rows - 1) as f32 * GAP) / rows as f32 - extra;
        across.min(down).min(max)
    };
    let top = (1..=count).map(side).fold(f32::MIN, f32::max);
    let cols = (1..=count)
        .filter(|&cols| side(cols) >= top - 0.5)
        .min_by_key(|&cols| {
            let rows = count.div_ceil(cols);
            (cols * rows - count, rows)
        })
        .unwrap_or(1);
    (side(cols), cols)
}

/// The height of a body `width` wide past which its `count` pictures grow no
/// more: each at `MAX`, or as wide as the body, over two lines of its name.
pub(super) fn tallest(width: f32, count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let side = MAX.min(width.max(1.0));
    let cols = (((width + GAP) / (side + GAP)).floor() as usize).max(1);
    let rows = count.div_ceil(cols) as f32;
    // a little more than two lines of `NAME_SIZE` take
    rows * (side + name_room(2, NAME_SIZE * 1.4) + GAP) - GAP
}

/// How `count` pictures fill a tile's body of `width` × `height` points;
/// `line`, the height of one line of a name at `NAME_SIZE`.
///
/// The pictures are as large as lets them all show, from `THUMB` up to the
/// body's height and at most `MAX`. From `NAMED_ONE`, each carries its name
/// on one line, on two from `NAMED` or when the tile has the room for them
/// without shrinking the pictures, as long as the pictures keep most of
/// their size for it. When they cannot all show even at `THUMB`, as many as
/// fit do, the last cell left for "+N".
pub(super) fn fit(width: f32, height: f32, count: usize, line: f32) -> Fit {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let max = MAX.min(height);
    let least = THUMB.min(height);
    let plain = |side: f32, cols: usize, shown: usize| Fit {
        side: side.floor().max(1.0),
        cols,
        shown,
        name_lines: 0,
        line,
        across: GAP,
    };
    if count == 0 {
        return plain(least, 1, 0);
    }
    let (side, cols) = largest(width, height, count, 0.0, max);
    if side >= least {
        for lines in [2, 1] {
            let (named, cols) = largest(width, height, count, name_room(lines, line), max);
            // two lines from `NAMED`, or where they cost the pictures nothing
            let enough = lines == 1 || named >= NAMED || named >= side - 0.5;
            if named >= NAMED_ONE && named >= side * NAMED_SHARE && enough {
                return Fit {
                    name_lines: lines,
                    ..plain(named, cols, count)
                };
            }
        }
        return plain(side, cols, count);
    }
    // even the least pictures cannot hold them all: as many as fit at that
    // size, grown to fill the body, the last cell kept for "+N"
    let cols = (((width + GAP) / (least + GAP)).floor() as usize).max(1);
    let rows = (((height + GAP) / (least + GAP)).floor() as usize).max(1);
    let across = (width - (cols - 1) as f32 * GAP) / cols as f32;
    let down = (height - (rows - 1) as f32 * GAP) / rows as f32;
    let room = cols * rows;
    let shown = if count > room { room - 1 } else { count };
    plain(across.min(down).min(max), cols, shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: f32 = 14.0;

    fn rows(f: &Fit, count: usize) -> usize {
        f.cells(count).div_ceil(f.cols)
    }

    #[test]
    fn a_lone_piece_on_a_low_tile_keeps_one_line_of_its_name() {
        // 88 without its name; 71 and a line, most of its size kept
        let f = fit(197.0, 88.0, 1, LINE);
        assert_eq!((f.side, f.shown, f.name_lines), (71.0, 1, 1));
    }

    #[test]
    fn a_tile_too_low_for_a_name_gives_the_picture_all_its_height() {
        let f = fit(197.0, 60.0, 1, LINE);
        assert_eq!((f.side, f.shown, f.name_lines), (60.0, 1, 0));
    }

    #[test]
    fn a_lone_piece_stops_at_the_largest_side_and_carries_its_name() {
        let f = fit(600.0, 400.0, 1, LINE);
        assert_eq!((f.side, f.shown, f.name_lines), (MAX, 1, 2));
    }

    #[test]
    fn no_picture_grows_past_the_tallest_height() {
        for width in [120.0, 314.0, 449.0, 700.0] {
            for count in 1..=12 {
                let tall = tallest(width, count);
                assert_eq!(
                    fit(width, tall, count, LINE).side,
                    fit(width, tall * 3.0, count, LINE).side,
                    "{width} {count}"
                );
            }
        }
        assert_eq!(tallest(314.0, 0), 0.0);
    }

    #[test]
    fn eight_pieces_all_show_on_a_small_tile() {
        let f = fit(197.0, 88.0, 8, LINE);
        assert_eq!((f.side, f.cols, rows(&f, 8), f.shown), (41.0, 4, 2, 8));
        assert_eq!(f.cells(8), 8);
    }

    #[test]
    fn rows_are_balanced_rather_than_left_short() {
        // two rows of four, not five and three: same side, nothing empty
        let f = fit(449.0, 152.0, 8, LINE);
        assert_eq!((f.cols, rows(&f, 8), f.side), (4, 2, 73.0));
    }

    #[test]
    fn plus_n_only_when_even_the_least_pictures_cannot_hold_them_all() {
        let f = fit(197.0, 88.0, 20, LINE);
        assert_eq!((f.cols, rows(&f, 20)), (4, 2));
        assert_eq!(f.shown, 7);
        assert_eq!(f.cells(20), 8);
        assert!(f.side >= THUMB);
    }

    #[test]
    fn big_pictures_carry_their_names_small_ones_do_not() {
        let two = fit(449.0, 152.0, 2, LINE);
        assert_eq!((two.side, two.name_lines), (121.0, 2));
        // one row of five leaves the room of two lines under them for free
        let five = fit(449.0, 152.0, 5, LINE);
        assert_eq!((five.side, five.cols, five.name_lines), (85.0, 5, 2));
        let eight = fit(197.0, 88.0, 8, LINE);
        assert_eq!((eight.side, eight.name_lines), (41.0, 0));
    }

    #[test]
    fn a_name_takes_one_line_where_two_would_shrink_the_pictures_too_much() {
        // two rows of three: 82 without names, 65 with one line, 51 with two
        let f = fit(300.0, 170.0, 6, LINE);
        assert_eq!(f.name_lines, 1, "{f:?}");
        assert!(f.side >= NAMED_ONE && f.side < NAMED, "{f:?}");
    }

    #[test]
    fn pictures_go_apart_for_their_names_as_far_as_the_place_is_wide() {
        // a pair of boots on a wide place
        let pair = fit(400.0, 115.0, 2, LINE);
        assert_eq!(pair.name_width(400.0, 2), pair.side, "no wider than the picture");
        let apart = pair.spread(400.0);
        assert_eq!(apart.side, pair.side);
        assert!(apart.name_width(400.0, 2) > 1.5 * pair.side, "{apart:?}");
        for width in [120.0, 197.0, 300.0, 449.0, 700.0] {
            for count in 2..=12 {
                let f = fit(width, 152.0, count, LINE).spread(width);
                let names = f.cols as f32 * (f.name_width(width, count) + GAP) - GAP;
                assert!(names <= width + 0.5 || f.across == GAP, "{width} {count}: {f:?}");
            }
        }
        // a piece alone has the whole place
        assert_eq!(fit(400.0, 115.0, 1, LINE).name_width(400.0, 1), 400.0);
    }

    #[test]
    fn an_empty_place_shows_no_picture() {
        let f = fit(300.0, 120.0, 0, LINE);
        assert_eq!((f.shown, f.cells(0)), (0, 0));
    }

    #[test]
    fn the_block_always_stays_inside_the_body() {
        for width in [60.0, 120.0, 197.0, 300.0, 449.0, 700.0] {
            for height in [16.0, 40.0, 88.0, 152.0, 260.0] {
                for count in 1..=40 {
                    let f = fit(width, height, count, LINE);
                    let cells = f.cells(count);
                    let body = Rect::from_min_size(pos2(100.0, 50.0), Vec2::new(width, height));
                    let origin = f.origin(body, cells);
                    let last = f.cell(origin, cells - 1);
                    let first = f.cell(origin, 0);
                    let names = name_room(f.name_lines, LINE);
                    assert!(f.side >= 1.0);
                    assert!(cells >= 1 && f.shown <= count);
                    assert!(
                        f.shown == count || f.cols * rows(&f, count) == cells,
                        "{width}x{height} {count}: {f:?}"
                    );
                    if width >= THUMB {
                        assert!(first.left() >= body.left() - 0.5, "{width}x{height} {count}: {f:?}");
                        assert!(origin.x + f.block(cells).x <= body.right() + 0.5, "{width}x{height} {count}: {f:?}");
                        assert!(first.top() >= body.top() - 0.5, "{width}x{height} {count}: {f:?}");
                        assert!(last.bottom() + names <= body.bottom() + 0.5, "{width}x{height} {count}: {f:?}");
                    }
                }
            }
        }
    }
}
