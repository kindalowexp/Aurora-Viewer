//! The objects of the Studio's changes between the click and the avatar.
//!
//! **On their way.** The simulator refuses or loses some attachment requests
//! when many leave at once on a busy region ("Attempt to rez an object
//! failed", `aurora-net` `session/attach_queue.rs`), and a request that was
//! refused is not sent again. Once no object of the wear has arrived for
//! `QUIET`, those still missing are asked for again, added on their point,
//! at most `MAX_TRIES` times; then the Studio lists them. Aurora's own: the
//! Second Life viewer and Firestorm leave them off.
//!
//! **Worn from the click on.** An object is linked in the Current Outfit
//! only some seconds after it arrived (`World::update_attachment_inventory`,
//! as LLAttachmentsMgr does), so that the links alone show a new piece late
//! and let the next change leave it on. `Arrivals` knows what the Studio
//! asked for and took off meanwhile (`Moving`), and takes a piece off that
//! arrives after a later change took it off already.

use super::inventory::{original, outfit_contents};
use crate::world::appearance::Action;
use crate::world::inventory::Inventory;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The least time a wear is given before anything is asked again.
pub const FIRST_CHECK: Duration = Duration::from_secs(20);
/// How long no object of the wear may arrive before the missing ones are
/// asked again: past the attach queue's 10 s wait for each object and its
/// 5 s pause after a refusal.
pub const QUIET: Duration = Duration::from_secs(20);
/// How often the missing objects are asked again before the Studio shows them.
pub const MAX_TRIES: u8 = 2;
/// How long an object taken off before it arrived is still expected: past
/// the attach queue's waits for a whole look.
const LATE: Duration = Duration::from_secs(90);
/// How long an object taken off may stay on the avatar before the Studio
/// shows it again: the region did not take it off.
const GOING: Duration = Duration::from_secs(10);

/// What the avatar does not tell yet: the objects that are on their way,
/// each with the point it was asked for (0: its own), and those taken off
/// that may still be on it, or arrive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moving {
    pub coming: Vec<(Uuid, u8)>,
    pub going: Vec<Uuid>,
}

/// An object a wear puts on.
#[derive(Clone, Copy, Debug)]
struct Item {
    id: Uuid,
    /// The point asked for (0: the object's own).
    point: u8,
    /// It was on the avatar once. Taken off later, it is not asked again.
    arrived: bool,
}

#[derive(Clone, Debug)]
pub struct Follow {
    items: Vec<Item>,
    started: Instant,
    last_progress: Instant,
    tries: u8,
    gave_up: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Still on its way.
    Wait,
    /// Everything that is still wanted is on.
    Done,
    /// Ask for these again.
    Retry(Vec<(Uuid, u8)>),
    /// Asked for too often: show these to the user.
    GiveUp(Vec<Uuid>),
    /// These arrived after a later change took them off: take them off.
    TakeOff(Vec<Uuid>),
}

impl Follow {
    /// `None` when the wear puts no object on.
    pub fn new(items: Vec<(Uuid, u8)>, now: Instant) -> Option<Self> {
        (!items.is_empty()).then(|| Self {
            items: items.into_iter().map(|(id, point)| Item { id, point, arrived: false }).collect(),
            started: now,
            last_progress: now,
            tries: 0,
            gave_up: false,
        })
    }

    /// The outfit write is not acknowledged yet: no request has left, so the
    /// clocks start again.
    pub fn hold(&mut self, now: Instant) {
        self.started = now;
        self.last_progress = now;
    }

    /// The objects that have not arrived.
    fn coming(&self) -> Vec<(Uuid, u8)> {
        self.items.iter().filter(|i| !i.arrived).map(|i| (i.id, i.point)).collect()
    }

    /// `attached`: the object is on the avatar.
    pub fn step(&mut self, attached: impl Fn(Uuid) -> bool, now: Instant) -> Step {
        for item in self.items.iter_mut().filter(|i| !i.arrived) {
            if attached(item.id) {
                item.arrived = true;
                self.last_progress = now;
            }
        }
        let missing = self.coming();
        if missing.is_empty() {
            return Step::Done;
        }
        if now.saturating_duration_since(self.started) < FIRST_CHECK || now.saturating_duration_since(self.last_progress) < QUIET {
            return Step::Wait;
        }
        if self.tries < MAX_TRIES {
            self.tries += 1;
            self.hold(now);
            return Step::Retry(missing);
        }
        self.gave_up = true;
        Step::GiveUp(missing.into_iter().map(|(id, _)| id).collect())
    }

    /// The user asks once more after the Studio listed what is missing.
    pub fn again(&mut self, now: Instant) {
        self.tries = 0;
        self.gave_up = false;
        self.started = now.checked_sub(FIRST_CHECK).unwrap_or(now);
        self.last_progress = now.checked_sub(QUIET).unwrap_or(now);
    }
}

/// A change of the Studio's whose outfit write is not acknowledged yet.
#[derive(Clone, Debug)]
struct Sent {
    request: Uuid,
    /// The objects it asks for, each with its point.
    wear: Vec<(Uuid, u8)>,
    /// The objects it takes off, of those on the avatar or on their way.
    off: Vec<Uuid>,
}

/// An object a change took off.
#[derive(Clone, Copy, Debug)]
struct Leaving {
    item: Uuid,
    /// It had not arrived yet: taken off once it does.
    late: bool,
    since: Instant,
}

/// The objects of the Studio's changes, followed until the avatar shows
/// them. A change counts once its outfit write is acknowledged: until then
/// the board shows the outfit it was made from.
#[derive(Default)]
pub struct Arrivals {
    sent: Option<Sent>,
    follow: Option<Follow>,
    leaving: Vec<Leaving>,
}

impl Arrivals {
    /// Nothing is on its way: `step` has nothing to do.
    pub fn idle(&self) -> bool {
        self.sent.is_none() && self.follow.is_none() && self.leaving.is_empty()
    }

    /// Objects the last changes asked for are still expected.
    pub fn following(&self) -> bool {
        self.sent.is_some() || self.follow.as_ref().is_some_and(|f| !f.gave_up)
    }

    /// The Studio's change `request` left: it asks for the objects `wear`
    /// and takes `off` some of those on the avatar or on their way.
    pub fn sent(&mut self, request: Uuid, wear: Vec<(Uuid, u8)>, off: Vec<Uuid>) {
        self.sent = Some(Sent { request, wear, off });
    }

    /// The outfit write of `request` was refused: the change never was.
    pub fn refused(&mut self, request: Uuid) {
        self.sent = self.sent.take().filter(|sent| sent.request != request);
    }

    /// The user asks for what is missing once more.
    pub fn again(&mut self, now: Instant) {
        if let Some(follow) = self.follow.as_mut() {
            follow.again(now);
        }
    }

    /// What the avatar does not tell yet.
    pub fn moving(&self) -> Moving {
        Moving {
            coming: self.follow.as_ref().map(Follow::coming).unwrap_or_default(),
            going: self.leaving.iter().map(|l| l.item).collect(),
        }
    }

    /// The change `sent` is acknowledged: its objects are asked for now.
    /// What an earlier one asked for and this one keeps stays expected,
    /// unless the Studio gave up on it.
    fn landed(&mut self, sent: Sent, points: &HashMap<Uuid, u8>, now: Instant) {
        let mut items = self.follow.take().filter(|f| !f.gave_up).map(|f| f.coming()).unwrap_or_default();
        items.retain(|(id, _)| !sent.off.contains(id) && !sent.wear.iter().any(|(worn, _)| worn == id));
        items.extend(sent.wear);
        self.leaving
            .retain(|l| !sent.off.contains(&l.item) && !items.iter().any(|(id, _)| *id == l.item));
        self.leaving.extend(sent.off.into_iter().map(|item| Leaving {
            item,
            late: !points.contains_key(&item),
            since: now,
        }));
        self.follow = Follow::new(items, now);
    }

    /// One look at the avatar: `pending` is the outfit change on its way
    /// (its request, and whether it changes what is worn), `points` the
    /// objects on the avatar.
    pub fn step(&mut self, pending: Option<(Uuid, bool)>, points: &HashMap<Uuid, u8>, now: Instant) -> Step {
        if let Some((request, wears)) = pending {
            if wears && self.sent.as_ref().is_none_or(|sent| sent.request != request) {
                // the outfit changes outside the Studio: what it still
                // expected may be unwanted now
                *self = Self::default();
                return Step::Done;
            }
            if let Some(follow) = self.follow.as_mut() {
                follow.hold(now);
            }
            return Step::Wait;
        }
        if let Some(sent) = self.sent.take() {
            self.landed(sent, points, now);
        }
        self.leaving.retain(|l| {
            let gone = now.saturating_duration_since(l.since);
            if l.late {
                gone < LATE
            } else {
                gone < GOING && points.contains_key(&l.item)
            }
        });
        let mut here = Vec::new();
        for l in self.leaving.iter_mut().filter(|l| l.late && points.contains_key(&l.item)) {
            l.late = false;
            l.since = now;
            here.push(l.item);
        }
        if !here.is_empty() {
            return Step::TakeOff(here);
        }
        let Some(follow) = self.follow.as_mut() else {
            return Step::Wait;
        };
        let step = follow.step(|id| points.contains_key(&id), now);
        if step == Step::Done {
            self.follow = None;
        }
        step
    }
}

/// The objects `action` takes off, of those `on` the avatar or on their
/// way to it; `wear` is what it asks for.
pub fn taken_off(inv: &Inventory, action: &Action, on: impl IntoIterator<Item = Uuid>, wear: &[(Uuid, u8)]) -> Vec<Uuid> {
    let named = |ids: &[Uuid]| ids.iter().filter_map(|id| original(inv, *id)).collect::<HashSet<Uuid>>();
    let (these, others) = match action {
        Action::Force { remove, .. } => (named(remove), false),
        Action::RemoveItems(items) => (named(items), false),
        // a whole outfit in place of what is worn
        Action::Wear(folder, false) => (outfit_contents(inv, *folder).into_iter().collect(), true),
        _ => return Vec::new(),
    };
    let mut off: Vec<Uuid> = on
        .into_iter()
        .filter(|id| these.contains(id) != others)
        .filter(|id| !crate::world::appearance::is_bridge(inv, *id) && !wear.iter().any(|(worn, _)| worn == id))
        .collect();
    off.sort_unstable();
    off.dedup();
    off
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn on(list: &[u128]) -> HashMap<Uuid, u8> {
        list.iter().map(|n| (id(*n), 1)).collect()
    }

    /// The Studio's change `n`, sent and acknowledged with `avatar` on.
    fn change(a: &mut Arrivals, n: u128, wear: &[u128], off: &[u128], avatar: &[u128], now: Instant) -> Step {
        let request = id(1000 + n);
        a.sent(
            request,
            wear.iter().map(|w| (id(*w), 0)).collect(),
            off.iter().map(|o| id(*o)).collect(),
        );
        assert_eq!(a.step(Some((request, true)), &on(avatar), now), Step::Wait);
        a.step(None, &on(avatar), now)
    }

    fn coming(a: &Arrivals) -> Vec<Uuid> {
        a.moving().coming.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn a_change_counts_once_it_is_acknowledged() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        assert!(a.idle());
        // boots 2 in place of boots 1
        let request = id(1001);
        a.sent(request, vec![(id(2), 5)], vec![id(1)]);
        assert!(a.following());
        assert_eq!(a.step(Some((request, true)), &on(&[1]), t0), Step::Wait);
        assert_eq!(a.moving(), Moving::default(), "the board stays as it was");
        // acknowledged: the new pair is worn, the old one gone, before the
        // avatar shows either
        assert_eq!(a.step(None, &on(&[1]), t0), Step::Wait);
        assert_eq!(
            a.moving(),
            Moving {
                coming: vec![(id(2), 5)],
                going: vec![id(1)]
            }
        );
        assert_eq!(a.step(None, &on(&[2]), t0), Step::Done);
        assert_eq!(a.moving(), Moving::default());
        assert!(a.idle());
    }

    #[test]
    fn a_refused_change_leaves_the_ones_before_it() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        change(&mut a, 1, &[2], &[], &[], t0);
        a.sent(id(1002), vec![(id(3), 0)], vec![id(2)]);
        a.refused(id(999));
        assert!(a.sent.is_some(), "another request");
        a.refused(id(1002));
        assert_eq!(a.step(None, &on(&[]), t0), Step::Wait);
        assert_eq!(coming(&a), [id(2)]);
    }

    #[test]
    fn a_piece_replaced_before_it_arrived_comes_off_when_it_does() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        change(&mut a, 1, &[2, 4], &[], &[], t0);
        // boots 3 in place of boots 2, which are still on their way; the
        // hat 4 of the first change is still expected
        change(&mut a, 2, &[3], &[2], &[], t0);
        assert_eq!(coming(&a), [id(4), id(3)]);
        assert_eq!(a.moving().going, [id(2)]);
        let t1 = t0 + Duration::from_secs(8);
        assert_eq!(a.step(None, &on(&[3, 4]), t1), Step::Done);
        // the boots arrive after all, while a link is written
        assert_eq!(a.step(Some((id(7), false)), &on(&[2, 3, 4]), t1), Step::Wait);
        assert_eq!(a.step(None, &on(&[2, 3, 4]), t1), Step::TakeOff(vec![id(2)]));
        assert_eq!(a.moving().going, [id(2)], "not shown meanwhile");
        assert_eq!(a.step(None, &on(&[2, 3, 4]), t1), Step::Wait, "asked once");
        assert_eq!(a.step(None, &on(&[3, 4]), t1), Step::Wait);
        assert!(a.idle());
    }

    #[test]
    fn a_piece_worn_again_is_not_taken_off() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        change(&mut a, 1, &[2], &[], &[], t0);
        change(&mut a, 2, &[], &[2], &[], t0);
        change(&mut a, 3, &[2], &[], &[], t0);
        assert_eq!(a.moving().going, Vec::<Uuid>::new());
        assert_eq!(a.step(None, &on(&[2]), t0), Step::Done);
        assert!(a.idle());
    }

    #[test]
    fn a_piece_the_region_keeps_on_is_shown_again() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        change(&mut a, 1, &[], &[1], &[1], t0);
        assert_eq!(a.moving().going, [id(1)]);
        assert_eq!(a.step(None, &on(&[1]), t0 + GOING), Step::Wait);
        assert!(a.idle());
    }

    #[test]
    fn a_change_made_elsewhere_ends_the_following() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        change(&mut a, 1, &[2], &[1], &[1], t0);
        // a look renamed, a link written: nothing worn changes
        assert_eq!(a.step(Some((id(7), false)), &on(&[1]), t0), Step::Wait);
        assert!(!a.idle());
        // an outfit worn from the inventory
        assert_eq!(a.step(Some((id(8), true)), &on(&[1]), t0), Step::Done);
        assert!(a.idle());
    }

    #[test]
    fn what_the_studio_gave_up_on_is_not_asked_with_the_next_change() {
        let t0 = Instant::now();
        let mut a = Arrivals::default();
        change(&mut a, 1, &[2], &[], &[], t0);
        let mut now = t0;
        for _ in 0..MAX_TRIES {
            now += FIRST_CHECK;
            assert_eq!(a.step(None, &on(&[]), now), Step::Retry(vec![(id(2), 0)]));
        }
        now += FIRST_CHECK;
        assert_eq!(a.step(None, &on(&[]), now), Step::GiveUp(vec![id(2)]));
        assert!(!a.following());
        assert_eq!(coming(&a), [id(2)], "still on the board, marked as missing");
        change(&mut a, 2, &[3], &[], &[], now);
        assert_eq!(coming(&a), [id(3)]);
    }

    #[test]
    fn a_change_says_what_it_takes_off() {
        let inv = Inventory::default();
        // the inventory knows no item here: nothing is named
        let force = Action::Force {
            remove: vec![id(1)],
            wear: Vec::new(),
        };
        assert!(taken_off(&inv, &force, [id(1), id(2)], &[]).is_empty());
        let outfit = Action::Wear(id(50), false);
        assert_eq!(taken_off(&inv, &outfit, [id(2), id(1), id(2)], &[(id(1), 0)]), [id(2)]);
        assert!(
            taken_off(&inv, &Action::Wear(id(50), true), [id(1)], &[]).is_empty(),
            "added to what is worn"
        );
    }
}
