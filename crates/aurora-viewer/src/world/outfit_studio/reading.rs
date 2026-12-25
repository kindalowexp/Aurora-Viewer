//! What the Studio reads of the whole inventory: the product cards
//! (`variants`), the objects left out as furniture (`furniture`), the
//! unpack boxes (`unpack`), what the rules say of each piece (`shelf`) and
//! what each is on its card (`roles`). Aurora's own.
//!
//! One reading walks every item a few times and compares names, a quarter
//! of a second with a big wardrobe, and each wear changes the inventory and
//! the Studio's data several times. While the window is open it is
//! therefore made on a thread of its own, on a copy of the folders and items
//! (`mirror`), and the frame goes on with the last one until the next is
//! there (`Reader::follow`): what a new reading finds shows a moment later,
//! and no frame waits for it. One reading runs at a time, the next for
//! whatever is newest when it ends, at most once per `cache::LIST_GAP` for a
//! change of the inventory alone. A small inventory is read by the frame
//! that asks, sooner than a thread answers (`SMALL`), and so is any
//! inventory for who asks without a window (`Reader::now`).

use super::cache::{self, Rebuild};
use super::mirror::Mirror;
use super::roles::Cards;
use super::shelf::Shelf;
use super::variants::{self, Body, Groups, Stems};
use super::{Data, furniture, unpack};
use crate::world::inventory::Inventory;
use crossbeam_channel::{Receiver, TryRecvError};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// An inventory of at most this many items, links included, is read by the
/// frame that asks.
pub const SMALL: usize = 300;

/// One reading of the inventory. What a new one finds unchanged is shared
/// with the one before, so that comparing the parts' pointers tells what
/// changed.
#[derive(Debug, Default)]
pub struct Reading {
    /// The inventory's generation and the data's revision it was made for.
    pub generation: u64,
    pub revision: u64,
    /// The product cards.
    pub groups: Arc<Groups>,
    /// The objects left out as probably furniture (`furniture::hidden`).
    pub furniture: Arc<HashSet<Uuid>>,
    /// The boxes left out (`unpack::hidden`).
    pub hidden_boxes: Arc<HashSet<Uuid>>,
    /// What the inventory says of every box.
    pub boxes: Arc<unpack::Index>,
    /// What only the window asks for; `None` in a reading made for who asks
    /// without one.
    pub ahead: Option<Ahead>,
}

/// What the wardrobe's list looks up, found with the reading.
#[derive(Debug, Default)]
pub struct Ahead {
    /// What the rules say of each piece.
    pub shelf: Shelf,
    /// What each is on its card.
    pub cards: Cards,
}

impl Reading {
    /// Whether it was made for the inventory at `generation` and the data at
    /// `revision`, or later.
    pub fn covers(&self, (generation, revision): (u64, u64)) -> bool {
        self.generation >= generation && self.revision >= revision
    }

    fn of(inv: &Inventory, data: &Data, revision: u64, worn: &HashSet<Uuid>, stems: &mut Stems, last: Option<&Reading>) -> Self {
        let groups = variants::find(inv, data, stems);
        Self {
            generation: inv.generation,
            revision,
            groups: kept(groups, last.map(|r| &r.groups)),
            furniture: kept(furniture::hidden(inv, data, worn), last.map(|r| &r.furniture)),
            hidden_boxes: kept(unpack::hidden(inv, data), last.map(|r| &r.hidden_boxes)),
            boxes: unpack::index(inv),
            ahead: None,
        }
    }

    /// For the window: what it looks up too, the worn body being `body`. The
    /// shelf is read beside the cards, on a thread of its own.
    fn whole(
        inv: &Inventory,
        data: &Arc<Data>,
        revision: u64,
        (worn, body): (&HashSet<Uuid>, Body),
        stems: &mut Stems,
        last: Option<&Reading>,
    ) -> Self {
        let shelf = || Shelf::read(inv, data, last.and_then(|r| r.ahead.as_ref()).map(|a| &a.shelf));
        let (mut reading, shelf) = std::thread::scope(|scope| {
            let beside = std::thread::Builder::new()
                .name("aurora-outfit-studio-shelf".into())
                .spawn_scoped(scope, shelf);
            let reading = Self::of(inv, data, revision, worn, stems, last);
            let shelf = beside.ok().and_then(|thread| thread.join().ok()).unwrap_or_else(shelf);
            (reading, shelf)
        });
        let cards = Cards::read(inv, data, &reading.groups, body);
        reading.ahead = Some(Ahead { shelf, cards });
        reading
    }
}

/// `new`, as the last reading holds it when it is the same.
fn kept<T: PartialEq>(new: T, last: Option<&Arc<T>>) -> Arc<T> {
    match last {
        Some(last) if **last == new => Arc::clone(last),
        _ => Arc::new(new),
    }
}

/// What a reading is made for: the inventory's root and generation, the
/// data's revision, and the worn items (how many, and their ids folded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    root: Uuid,
    generation: u64,
    revision: u64,
    worn: (usize, u128),
}

impl Key {
    fn of(inv: &Inventory, revision: u64, worn: &HashSet<Uuid>) -> Self {
        Self {
            root: inv.root,
            generation: inv.generation,
            revision,
            worn: (worn.len(), worn.iter().fold(0, |acc, id| acc ^ id.as_u128())),
        }
    }
}

/// What a thread's reading gives back: the reading, and what the next one
/// goes on with.
type Answer = (Reading, Stems, Mirror);

/// The last reading, the one under way, and the names as last read.
#[derive(Default)]
pub struct Reader {
    done: Option<(Key, Arc<Reading>)>,
    running: Option<(Key, Receiver<Answer>)>,
    /// The last reading begun: what for, and when.
    begun: Option<(Key, Instant)>,
    /// The readings of the names (`variants::Stems`); with the thread while
    /// one runs.
    stems: Stems,
    /// The copy of the inventory the threads read; with the thread while one
    /// runs.
    mirror: Mirror,
    /// The worn items as the window last gave them.
    worn: Arc<HashSet<Uuid>>,
    /// The window is open and calls `follow` every frame.
    followed: bool,
    /// The last reading was made without a window (`now`) and lacks what
    /// only the window asks for (`Reading::ahead`).
    partly: bool,
}

impl Reader {
    /// Keeps the reading up with the inventory, the data (at `revision`) and
    /// the worn items (`body` tells the body they are); the window calls it
    /// once a frame while it is open.
    /// `wake` is called on the reading thread once a reading is ready, to
    /// bring the frame that takes it. Some when a frame is wanted after that
    /// long, for a change that waits.
    pub fn follow(
        &mut self,
        inv: &Inventory,
        data: &Arc<Data>,
        revision: u64,
        (worn, body): (&HashSet<Uuid>, impl FnOnce() -> Body),
        wake: impl FnOnce() + Send + 'static,
        now: Instant,
    ) -> Option<Duration> {
        self.followed = true;
        if *self.worn != *worn {
            self.worn = Arc::new(worn.clone());
        }
        self.receive();
        let want = Key::of(inv, revision, worn);
        if self.running.is_some() || (!self.partly && self.done.as_ref().is_some_and(|(key, _)| *key == want)) {
            return None;
        }
        let asked = self.partly
            || self
                .begun
                .is_none_or(|(key, _)| key.root != want.root || key.revision != want.revision);
        let at = self.begun.map(|(_, at)| at);
        match cache::rebuild(at, asked, true, !inv.background_idle, now) {
            Rebuild::Now => {
                self.begin(inv, data, want, body(), wake, now);
                None
            }
            Rebuild::Later(wait) => Some(wait),
            Rebuild::No => None,
        }
    }

    /// The window closed: who asks next gets the inventory as it is then.
    pub fn unfollow(&mut self) {
        self.followed = false;
    }

    /// The last reading of this inventory; none before the first ends.
    pub fn last(&self, inv: &Inventory) -> Option<Arc<Reading>> {
        let (key, reading) = self.done.as_ref()?;
        (key.root == inv.root).then(|| Arc::clone(reading))
    }

    /// The last reading while the window keeps it up (`follow`), empty before
    /// the first ends; else the inventory as it is now.
    pub fn get(&mut self, inv: &Inventory, data: &Data, revision: u64) -> Arc<Reading> {
        if self.followed {
            self.last(inv).unwrap_or_default()
        } else {
            self.now(inv, data, revision)
        }
    }

    /// `get`, the first reading waited for: for a change the user makes right
    /// after the window opened.
    pub fn ready(&mut self, inv: &Inventory, data: &Data, revision: u64) -> Arc<Reading> {
        match self.last(inv).filter(|_| self.followed) {
            Some(reading) => reading,
            None => self.now(inv, data, revision),
        }
    }

    /// The inventory as it is now, read here unless the last reading is of
    /// it; a reading under way is waited for.
    pub fn now(&mut self, inv: &Inventory, data: &Data, revision: u64) -> Arc<Reading> {
        if let Some((key, rx)) = self.running.take() {
            let answer = rx.recv().ok();
            self.take(key, answer);
        }
        let want = Key::of(inv, revision, &self.worn);
        match &self.done {
            Some((key, reading)) if *key == want => Arc::clone(reading),
            _ => {
                self.begun = Some((want, Instant::now()));
                self.partly = true;
                self.read(inv, data, want)
            }
        }
    }

    /// Takes the reading under way once it is ready.
    fn receive(&mut self) {
        let Some((key, rx)) = &self.running else {
            return;
        };
        let key = *key;
        let answer = match rx.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        self.running = None;
        self.take(key, answer);
    }

    fn take(&mut self, key: Key, answer: Option<Answer>) {
        let reading = match answer {
            Some((reading, stems, mirror)) => {
                self.stems = stems;
                self.mirror = mirror;
                Arc::new(reading)
            }
            None => {
                // the last one stands for it, so that a reading that cannot
                // end is not begun again at every frame
                log::warn!("outfit studio: reading the inventory stopped");
                self.done.take().map(|(_, reading)| reading).unwrap_or_default()
            }
        };
        self.done = Some((key, reading));
    }

    /// Reads here.
    fn read(&mut self, inv: &Inventory, data: &Data, want: Key) -> Arc<Reading> {
        let last = self.done.take().map(|(_, reading)| reading);
        let reading = Arc::new(Reading::of(inv, data, want.revision, &self.worn, &mut self.stems, last.as_deref()));
        self.done = Some((want, Arc::clone(&reading)));
        reading
    }

    /// Reads here for the window.
    fn read_whole(&mut self, inv: &Inventory, data: &Arc<Data>, want: Key, body: Body) {
        let last = self.done.take().map(|(_, reading)| reading);
        let worn = (&*self.worn, body);
        let reading = Reading::whole(inv, data, want.revision, worn, &mut self.stems, last.as_deref());
        self.done = Some((want, Arc::new(reading)));
    }

    /// Begins the reading for `want`, here for a small inventory or when no
    /// thread can be started.
    fn begin(&mut self, inv: &Inventory, data: &Arc<Data>, want: Key, body: Body, wake: impl FnOnce() + Send + 'static, now: Instant) {
        self.begun = Some((want, now));
        self.partly = false;
        if inv.items.len() <= SMALL {
            self.read_whole(inv, data, want, body);
            return;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        let mut mirror = std::mem::take(&mut self.mirror);
        mirror.follow(inv);
        let owned = Arc::clone(data);
        let worn = Arc::clone(&self.worn);
        let last = self.done.as_ref().map(|(_, reading)| Arc::clone(reading));
        let mut stems = std::mem::take(&mut self.stems);
        let again = body.clone();
        let spawned = std::thread::Builder::new()
            .name("aurora-outfit-studio-reading".into())
            .spawn(move || {
                let reading = Reading::whole(
                    mirror.inventory(),
                    &owned,
                    want.revision,
                    (&worn, body),
                    &mut stems,
                    last.as_deref(),
                );
                if tx.send((reading, stems, mirror)).is_ok() {
                    wake();
                }
            });
        match spawned {
            Ok(_) => self.running = Some((want, rx)),
            Err(error) => {
                log::warn!("outfit studio: cannot read the inventory on a thread: {error}");
                self.read_whole(inv, data, want, again);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use crate::world::outfit_studio::AT_OBJECT;
    use aurora_net::inventory::{InvFolder, InvItem};

    const WAIT: Duration = Duration::from_secs(30);

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, name: &str) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: name.into(),
                    type_default: if parent == 0 { 8 } else { -1 },
                    ..Default::default()
                },
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
        if let Some(p) = inv.folders.get_mut(&id(parent)) {
            p.children.push(id(n));
        }
    }

    /// `point`: the attachment point an object was last worn on.
    fn object(inv: &mut Inventory, n: u128, parent: u128, name: &str, point: u32) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type: AT_OBJECT,
                flags: point,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
        inv.generation += 1;
    }

    /// Boots in two versions, their box and a chair; the inventory loaded.
    fn inventory() -> Inventory {
        let mut inv = Inventory {
            root: id(1),
            background_idle: true,
            ..Default::default()
        };
        folder(&mut inv, 1, 0, "My Inventory");
        folder(&mut inv, 10, 1, "Kira Boots");
        object(&mut inv, 11, 10, "Kira Boots Maitreya", 7);
        object(&mut inv, 12, 10, "Kira Boots Legacy", 7);
        folder(&mut inv, 20, 1, "Things");
        object(&mut inv, 21, 20, "Kira Boots (unpacker)", 0);
        object(&mut inv, 22, 20, "Oak Chair", 0);
        inv
    }

    /// The same with more things than a frame reads.
    fn big() -> Inventory {
        let mut inv = inventory();
        folder(&mut inv, 30, 1, "Rings");
        for n in 0..SMALL as u128 {
            object(&mut inv, 1_000 + n, 30, &format!("Ring of {n} stones"), 7);
        }
        inv
    }

    /// The reading that `follow` began, once it is there.
    fn ended(reader: &mut Reader) {
        let (key, rx) = reader.running.take().expect("a reading under way");
        let answer = rx.recv_timeout(WAIT).expect("it ends");
        reader.take(key, Some(answer));
    }

    fn follow(reader: &mut Reader, inv: &Inventory, data: &Arc<Data>, revision: u64, now: Instant) -> Option<Duration> {
        reader.follow(inv, data, revision, (&HashSet::new(), Body::default), || {}, now)
    }

    fn versions(reader: &Reader, inv: &Inventory, n: u128) -> usize {
        reader.last(inv).expect("a reading").groups.count(id(n))
    }

    #[test]
    fn a_reading_holds_the_cards_the_furniture_and_the_boxes() {
        let inv = inventory();
        let mut reader = Reader::default();
        assert!(reader.last(&inv).is_none(), "nothing read yet");
        let read = reader.now(&inv, &Data::default(), 1);
        assert_eq!(read.groups.count(id(11)), 2);
        assert_eq!(*read.furniture, HashSet::from([id(22)]));
        assert_eq!(*read.hidden_boxes, HashSet::from([id(21)]));
        assert!(read.boxes.looks_like_box(&inv.items[&id(21)]));
        assert_eq!(read.generation, inv.generation);
    }

    #[test]
    fn asked_without_a_window_it_reads_again_only_what_changed() {
        let mut inv = inventory();
        let data = Data::default();
        let mut reader = Reader::default();
        let first = reader.get(&inv, &data, 1);
        assert!(Arc::ptr_eq(&first, &reader.get(&inv, &data, 1)), "nothing changed");
        object(&mut inv, 13, 10, "Kira Boots Reborn", 7);
        let again = reader.get(&inv, &data, 1);
        assert_eq!(again.groups.count(id(11)), 3);
        assert!(Arc::ptr_eq(&first.furniture, &again.furniture), "the same as before is shared");
        // the data changed: at once
        let mut split = data;
        variants::Change::Ungroup(vec![id(13)]).apply(&mut split);
        let apart = reader.get(&inv, &split, 2);
        assert_eq!((apart.groups.count(id(11)), apart.groups.count(id(13))), (2, 1));
        // a renamed item is read again
        if let Some(it) = inv.items.get_mut(&id(12)) {
            it.name = "Kira Sandals Legacy".into();
        }
        inv.generation += 1;
        assert_eq!(reader.get(&inv, &split, 2).groups.of(id(11)), None);
    }

    #[test]
    fn a_small_inventory_is_read_by_the_frame_that_asks() {
        let mut inv = inventory();
        let data = Arc::default();
        let mut reader = Reader::default();
        let start = Instant::now();
        assert_eq!(follow(&mut reader, &inv, &data, 1, start), None);
        assert!(reader.running.is_none(), "no thread");
        assert_eq!(versions(&reader, &inv, 11), 2);
        // a change of the inventory soon after waits, one of the data does not
        object(&mut inv, 13, 10, "Kira Boots Reborn", 7);
        let soon = start + Duration::from_millis(10);
        assert_eq!(
            follow(&mut reader, &inv, &data, 1, soon),
            Some(cache::LIST_GAP - Duration::from_millis(10))
        );
        assert_eq!(versions(&reader, &inv, 11), 2);
        assert_eq!(follow(&mut reader, &inv, &data, 2, soon), None);
        assert_eq!(versions(&reader, &inv, 11), 3);
        // while the inventory loads a change waits longer
        inv.background_idle = false;
        object(&mut inv, 14, 10, "Kira Boots Belleza", 7);
        let wait = follow(&mut reader, &inv, &data, 2, soon + cache::LIST_GAP);
        assert_eq!(wait, Some(cache::LIST_GAP_LOADING - cache::LIST_GAP));
    }

    #[test]
    fn a_big_inventory_is_read_on_a_thread_and_the_frame_goes_on_with_the_last_reading() {
        let mut inv = big();
        let data = Arc::default();
        let mut reader = Reader::default();
        let start = Instant::now();
        let (tx, woken) = crossbeam_channel::bounded(1);
        reader.follow(
            &inv,
            &data,
            1,
            (&HashSet::new(), Body::default),
            move || tx.send(()).unwrap_or_default(),
            start,
        );
        assert!(reader.running.is_some(), "on a thread");
        assert!(reader.get(&inv, &data, 1).groups.is_empty(), "no frame waits for it");
        assert!(reader.last(&inv).is_none());
        woken.recv_timeout(WAIT).expect("the frame that takes it is asked for");
        assert_eq!(follow(&mut reader, &inv, &data, 1, start), None);
        assert!(reader.running.is_none(), "taken, and nothing to read again");
        let first = reader.last(&inv).expect("read");
        assert_eq!(first.groups.count(id(11)), 2);
        assert_eq!(
            *first.groups,
            *Reader::default().now(&inv, &data, 1).groups,
            "the same as read here"
        );
        // the inventory changes twice while one reading runs: the next takes both
        object(&mut inv, 13, 10, "Kira Boots Reborn", 7);
        let later = start + cache::LIST_GAP;
        assert_eq!(follow(&mut reader, &inv, &data, 1, later), None);
        object(&mut inv, 14, 10, "Kira Boots Belleza", 7);
        assert_eq!(follow(&mut reader, &inv, &data, 1, later + cache::LIST_GAP), None, "one at a time");
        assert_eq!(versions(&reader, &inv, 11), 2, "the last one until the next is there");
        assert!(
            Arc::ptr_eq(&first, &reader.ready(&inv, &data, 1)),
            "nor does a change the user makes"
        );
        assert!(first.covers((first.generation, 1)) && !first.covers((inv.generation, 1)) && !first.covers((0, 2)));
        ended(&mut reader);
        assert_eq!(versions(&reader, &inv, 11), 3);
        assert_eq!(follow(&mut reader, &inv, &data, 1, later + cache::LIST_GAP), None);
        ended(&mut reader);
        let last = reader.last(&inv).expect("read");
        assert_eq!(last.groups.count(id(11)), 4);
        assert!(Arc::ptr_eq(&first.furniture, &last.furniture), "the same as before is shared");
        // another account's inventory shows nothing of this one
        inv.root = id(2);
        assert!(reader.last(&inv).is_none());
    }

    #[test]
    fn who_asks_for_now_gets_the_inventory_as_it_is() {
        let mut inv = big();
        let data = Arc::default();
        let mut reader = Reader::default();
        let start = Instant::now();
        follow(&mut reader, &inv, &data, 1, start);
        object(&mut inv, 13, 10, "Kira Boots Reborn", 7);
        assert_eq!(
            reader.now(&inv, &data, 1).groups.count(id(11)),
            3,
            "a reading under way is waited for"
        );
        assert!(reader.running.is_none());
        let mut opened = Reader::default();
        follow(&mut opened, &inv, &data, 1, start);
        assert_eq!(
            opened.ready(&inv, &data, 1).groups.count(id(11)),
            3,
            "a change right after opening has the cards"
        );
        // the window closed: no older reading is given for good
        object(&mut inv, 14, 10, "Kira Boots Belleza", 7);
        assert_eq!(reader.get(&inv, &data, 1).groups.count(id(11)), 3, "while the window keeps it up");
        reader.unfollow();
        assert_eq!(reader.get(&inv, &data, 1).groups.count(id(11)), 4);
    }

    #[test]
    fn a_reading_that_cannot_end_is_not_begun_again() {
        let inv = big();
        let data = Arc::default();
        let mut reader = Reader::default();
        let start = Instant::now();
        follow(&mut reader, &inv, &data, 1, start);
        ended(&mut reader);
        let (tx, rx) = crossbeam_channel::bounded(1);
        drop(tx);
        let key = Key::of(&inv, 2, &HashSet::new());
        reader.running = Some((key, rx));
        assert_eq!(follow(&mut reader, &inv, &data, 2, start + WAIT), None);
        assert!(reader.running.is_none());
        assert_eq!(versions(&reader, &inv, 11), 2, "the last one stands for it");
    }
}
