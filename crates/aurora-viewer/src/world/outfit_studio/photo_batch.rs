//! Photos in one go: a run of the Studio's photo mode through every worn
//! piece whose card shows no picture. The app frames each piece as a
//! single photo does, takes its photo once the camera has come to rest,
//! waits until it is saved, then frames the next (`app::outfit_studio`);
//! this keeps the pieces in order, tells when the camera has arrived, and
//! counts what became of each piece (taken, failed, skipped) for the line
//! that ends the run. Aurora's own: the reference viewers take no pictures
//! of items.

use super::board::Place;
use glam::Vec3;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The least wait after the camera is sent to a piece before its photo is
/// taken: the camera glides there over its zoom time (0.4 s by default),
/// longer for a wide turn, and the pictures of the piece, seen closer than
/// before, come in sharper over the moment after.
pub const SETTLE_MIN: Duration = Duration::from_millis(1500);
/// The camera has stood still this long: it has arrived.
pub const STILL: Duration = Duration::from_millis(300);
/// The photo is taken after this long even when the camera never stands
/// quite still, so that a run never hangs on one piece.
pub const SETTLE_MAX: Duration = Duration::from_secs(5);
/// Moves of the eye or of the point looked at below this, in metres, are
/// standing still.
const STILL_DISTANCE: f32 = 0.002;
/// This many photos failing one after another end the run: the photos
/// themselves fail then, not one piece.
pub const FAILS_IN_A_ROW: usize = 3;

/// What a run came to, for the line that ends it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub taken: usize,
    pub failed: usize,
    pub skipped: usize,
    /// The pieces not reached, the one framed when the run was stopped
    /// included.
    pub left: usize,
}

/// A run through the pieces, one framed at a time.
#[derive(Clone, Debug)]
pub struct Batch {
    /// The pieces and the places that frame them, each once, in the order
    /// they are framed.
    pieces: Vec<(Uuid, Place)>,
    /// The piece framed now; `pieces.len()` once the run is through.
    at: usize,
    taken: usize,
    failed: usize,
    skipped: usize,
    /// The photos failed one after another, up to the last one taken.
    fails: usize,
    /// When the camera was sent to the framed piece.
    since: Instant,
    /// Since when the camera has stood still, and where it stood.
    still_since: Instant,
    last: Option<(Vec3, Vec3)>,
}

impl Batch {
    /// A run through `pieces`, the first one framed at `now`; the same
    /// piece listed twice is framed once. `None` when there is nothing to
    /// photograph.
    pub fn new(pieces: Vec<(Uuid, Place)>, now: Instant) -> Option<Batch> {
        let mut unique: Vec<(Uuid, Place)> = Vec::with_capacity(pieces.len());
        for piece in pieces {
            if !unique.iter().any(|(id, _)| *id == piece.0) {
                unique.push(piece);
            }
        }
        (!unique.is_empty()).then_some(Batch {
            pieces: unique,
            at: 0,
            taken: 0,
            failed: 0,
            skipped: 0,
            fails: 0,
            since: now,
            still_since: now,
            last: None,
        })
    }

    /// The piece framed now and its place; `None` once the run is through.
    pub fn current(&self) -> Option<(Uuid, Place)> {
        self.pieces.get(self.at).copied()
    }

    /// The framed piece's number, counted from 1, for "3 of 12".
    pub fn number(&self) -> usize {
        (self.at + 1).min(self.pieces.len())
    }

    /// How many pieces the run goes through.
    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// The share of the pieces dealt with, for the run's bar.
    pub fn progress(&self) -> f32 {
        self.at as f32 / self.pieces.len().max(1) as f32
    }

    /// Whether the camera, its eye at `eye` looking at `target` this frame,
    /// has arrived on the framed piece: past `SETTLE_MIN` and still for
    /// `STILL`, or past `SETTLE_MAX` whatever it does. A move of the
    /// user's own starts the stillness again: the photo waits for the
    /// camera to stop, up to `SETTLE_MAX`.
    pub fn settled(&mut self, eye: Vec3, target: Vec3, now: Instant) -> bool {
        let moved = self
            .last
            .is_none_or(|(e, t)| e.distance(eye) > STILL_DISTANCE || t.distance(target) > STILL_DISTANCE);
        if moved {
            self.still_since = now;
        }
        self.last = Some((eye, target));
        let waited = now.saturating_duration_since(self.since);
        waited >= SETTLE_MAX || (waited >= SETTLE_MIN && now.saturating_duration_since(self.still_since) >= STILL)
    }

    /// The camera was sent to the framed piece again at `now` (Frame it
    /// again): the wait starts over.
    pub fn reframed(&mut self, now: Instant) {
        self.since = now;
        self.still_since = now;
        self.last = None;
    }

    /// The framed piece's photo is saved: on to the next one, framed at
    /// `now`.
    pub fn taken(&mut self, now: Instant) {
        self.taken += 1;
        self.fails = 0;
        self.next(now);
    }

    /// The framed piece is left without a photo (Skip, or no longer worn):
    /// on to the next one.
    pub fn skip(&mut self, now: Instant) {
        if self.at < self.pieces.len() {
            self.skipped += 1;
        }
        self.next(now);
    }

    /// The framed piece's photo failed: noted, and on to the next one.
    /// True when the run ends here, `FAILS_IN_A_ROW` photos having failed
    /// one after another.
    pub fn fail(&mut self, now: Instant) -> bool {
        self.failed += 1;
        self.fails += 1;
        self.next(now);
        self.fails >= FAILS_IN_A_ROW
    }

    /// What the run has come to so far; stopped now, the pieces not
    /// reached are left.
    pub fn summary(&self) -> Summary {
        Summary {
            taken: self.taken,
            failed: self.failed,
            skipped: self.skipped,
            left: self.pieces.len() - self.at.min(self.pieces.len()),
        }
    }

    fn next(&mut self, now: Instant) {
        self.at = (self.at + 1).min(self.pieces.len());
        self.reframed(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn run(n: u128, now: Instant) -> Batch {
        let pieces = (1..=n).map(|i| (id(i), Place::Top)).collect();
        Batch::new(pieces, now).expect("pieces to photograph")
    }

    #[test]
    fn a_run_needs_a_piece_and_frames_each_piece_once() {
        let now = Instant::now();
        assert!(Batch::new(Vec::new(), now).is_none(), "nothing to photograph");
        let batch = Batch::new(vec![(id(1), Place::Hair), (id(2), Place::Shoes), (id(1), Place::Top)], now).expect("two pieces");
        assert_eq!(batch.len(), 2);
        assert_eq!(batch.current(), Some((id(1), Place::Hair)), "the first listing kept");
        assert_eq!(batch.number(), 1);
        assert_eq!(batch.progress(), 0.0);
    }

    #[test]
    fn each_piece_is_taken_skipped_or_failed_then_the_next_is_framed() {
        let now = Instant::now();
        let mut batch = run(4, now);
        batch.taken(now);
        assert_eq!(batch.current(), Some((id(2), Place::Top)));
        assert_eq!(batch.number(), 2, "2 of 4");
        batch.skip(now);
        assert_eq!(batch.current(), Some((id(3), Place::Top)));
        assert!(!batch.fail(now), "one failure does not end the run");
        assert_eq!(batch.progress(), 0.75);
        batch.taken(now);
        assert_eq!(batch.current(), None, "through");
        assert_eq!(batch.number(), 4, "never past the last");
        assert_eq!(
            batch.summary(),
            Summary {
                taken: 2,
                failed: 1,
                skipped: 1,
                left: 0
            }
        );
        // nothing more to skip once through
        batch.skip(now);
        assert_eq!(batch.summary().skipped, 1);
        assert_eq!(batch.current(), None);
    }

    #[test]
    fn stopped_midway_the_pieces_not_reached_are_left() {
        let now = Instant::now();
        let mut batch = run(12, now);
        for _ in 0..9 {
            batch.taken(now);
        }
        batch.skip(now);
        assert_eq!(batch.number(), 11);
        assert_eq!(
            batch.summary(),
            Summary {
                taken: 9,
                failed: 0,
                skipped: 1,
                left: 2
            },
            "the framed piece and the one after it"
        );
    }

    #[test]
    fn photos_failing_one_after_another_end_the_run() {
        let now = Instant::now();
        let mut batch = run(10, now);
        assert!(!batch.fail(now));
        assert!(!batch.fail(now));
        batch.taken(now);
        assert!(!batch.fail(now), "a photo taken starts the count again");
        assert!(!batch.fail(now));
        assert!(batch.fail(now), "the third failure in a row");
        assert_eq!(
            batch.summary(),
            Summary {
                taken: 1,
                failed: 5,
                skipped: 0,
                left: 4
            }
        );
    }

    #[test]
    fn the_photo_waits_for_the_camera_to_come_to_rest() {
        let start = Instant::now();
        let mut batch = run(2, start);
        let at = |ms: u128| start + Duration::from_millis(ms as u64);
        let (min, still) = (SETTLE_MIN.as_millis(), STILL.as_millis());
        let eye = Vec3::new(2.0, 0.0, 1.5);
        let target = Vec3::new(0.0, 0.0, 1.2);
        // still from the start, but not before the least wait
        assert!(!batch.settled(eye, target, at(0)));
        assert!(!batch.settled(eye, target, at(min / 2)));
        assert!(batch.settled(eye, target, at(min)));
        // gliding to the next piece for longer than the least wait, then
        // still long enough
        let next = min + 1000;
        batch.taken(at(next));
        let mut ms = next;
        let mut moving = eye;
        while ms < next + min + 500 {
            ms += 100;
            moving += Vec3::X * 0.1;
            assert!(!batch.settled(moving, target, at(ms)), "moving at {ms} ms");
        }
        assert!(!batch.settled(moving, target, at(ms + still - 1)), "still for less than STILL");
        assert!(batch.settled(moving, target, at(ms + still)));
        // a sway smaller than STILL_DISTANCE is standing still
        assert!(batch.settled(moving + Vec3::Z * 0.001, target, at(ms + still + 100)));
    }

    #[test]
    fn a_camera_that_never_rests_is_taken_after_the_longest_wait() {
        let start = Instant::now();
        let mut batch = run(1, start);
        let max = SETTLE_MAX.as_millis() as u64;
        let mut ms = 0;
        while ms < max {
            let eye = Vec3::new(2.0 + 0.01 * ms as f32, 0.0, 1.5);
            assert!(!batch.settled(eye, Vec3::ZERO, start + Duration::from_millis(ms)));
            ms += 50;
        }
        assert!(batch.settled(Vec3::new(9.0, 0.0, 0.0), Vec3::ZERO, start + SETTLE_MAX));
    }

    #[test]
    fn framing_again_starts_the_wait_over() {
        let start = Instant::now();
        let mut batch = run(1, start);
        let later = start + SETTLE_MIN + Duration::from_secs(1);
        assert!(!batch.settled(Vec3::ONE, Vec3::ZERO, start + Duration::from_millis(100)));
        assert!(batch.settled(Vec3::ONE, Vec3::ZERO, later));
        batch.reframed(later);
        assert!(!batch.settled(Vec3::ONE, Vec3::ZERO, later + STILL), "before the least wait");
        assert!(batch.settled(Vec3::ONE, Vec3::ZERO, later + SETTLE_MIN));
    }
}
