//! The pictures the user took of items in the Outfit Studio, read from
//! their files on threads: opening and decoding one takes a few
//! milliseconds, and a page of the wardrobe asks for many at once. The
//! window asks again at every frame for what it still misses, so only what
//! is in sight is read. Aurora's own.

use crate::world::outfit_studio::store;
use crossbeam_channel::{Receiver, Sender};
use std::collections::HashMap;
use std::path::Path;
use uuid::Uuid;

/// Files read at the same time; the others are asked for again.
const AT_ONCE: usize = 16;

/// A picture as read from its file, or why it could not be.
type Read = Result<egui::ColorImage, String>;

pub(super) struct Photos {
    /// The files being read, each with the number of its reading: an answer
    /// with another number is of a picture taken away or replaced since.
    reading: HashMap<Uuid, u64>,
    count: u64,
    done: (Sender<(Uuid, u64, Read)>, Receiver<(Uuid, u64, Read)>),
}

impl Default for Photos {
    fn default() -> Self {
        Self {
            reading: HashMap::new(),
            count: 0,
            done: crossbeam_channel::unbounded(),
        }
    }
}

fn read(path: &Path) -> Read {
    let image = image::open(path).map_err(|error| error.to_string())?.to_rgba8();
    Ok(colors(&image))
}

/// A picture as egui draws it.
pub(super) fn colors(image: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw())
}

impl Photos {
    /// Reads the picture of `item` in `dir` on a thread, unless it is being
    /// read or enough others are; `wake` once it is there.
    pub fn ask(&mut self, dir: &Path, item: Uuid, wake: impl FnOnce() + Send + 'static) {
        if self.reading.len() >= AT_ONCE || self.reading.contains_key(&item) {
            return;
        }
        self.count += 1;
        let number = self.count;
        self.reading.insert(item, number);
        let path = store::picture_path(dir, item);
        let done = self.done.0.clone();
        rayon::spawn(move || {
            if done.send((item, number, read(&path))).is_ok() {
                wake();
            }
        });
    }

    /// The picture of `item` was taken away or replaced: one being read is
    /// no longer it.
    pub fn forget(&mut self, item: Uuid) {
        self.reading.remove(&item);
    }

    /// The next picture read, none while there is none.
    pub fn next(&mut self) -> Option<(Uuid, Read)> {
        while let Ok((item, number, read)) = self.done.1.try_recv() {
            if self.reading.get(&item) == Some(&number) {
                self.reading.remove(&item);
                return Some((item, read));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(30);

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// A folder of the test's own, deleted with it.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("aurora_studio_photos_{}", Uuid::new_v4()));
            std::fs::create_dir_all(&path).expect("a folder");
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Asks for `item` and waits until its file is read.
    fn ask(photos: &mut Photos, dir: &Path, item: Uuid) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        photos.ask(dir, item, move || tx.send(()).unwrap_or_default());
        rx.recv_timeout(WAIT).expect("read");
    }

    #[test]
    fn a_picture_is_read_once_and_one_taken_away_is_not_shown() {
        let dir = Folder::new();
        let picture = image::RgbaImage::from_pixel(4, 2, image::Rgba([10, 20, 30, 255]));
        for n in [1, 2] {
            picture.save(store::picture_path(&dir.0, id(n))).expect("saved");
        }
        let mut photos = Photos::default();
        assert!(photos.next().is_none());
        ask(&mut photos, &dir.0, id(1));
        photos.ask(&dir.0, id(1), || panic!("asked for already"));
        let (item, read) = photos.next().expect("read");
        assert_eq!((item, read.expect("a picture")), (id(1), colors(&picture)));
        assert!(photos.next().is_none());
        // no such file
        ask(&mut photos, &dir.0, id(3));
        assert!(photos.next().is_some_and(|(item, read)| item == id(3) && read.is_err()));
        // taken away while it was read, then asked for again
        ask(&mut photos, &dir.0, id(2));
        photos.forget(id(2));
        ask(&mut photos, &dir.0, id(2));
        assert!(photos.next().is_some_and(|(item, _)| item == id(2)));
        assert!(photos.next().is_none(), "the first one was dropped");
    }

    #[test]
    fn only_so_many_are_read_at_once() {
        let dir = Folder::new();
        let mut photos = Photos::default();
        for n in 0..100 {
            photos.ask(&dir.0, id(n), || {});
        }
        assert_eq!(photos.reading.len(), AT_ONCE);
    }
}
