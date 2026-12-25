//! The Studio's file in the account's folder (`settings::account_dir`),
//! read and written on a thread of its own as `hud_lock.rs` does: the frame
//! never waits on the disk. A write goes to a `.tmp` file first and is
//! renamed over the old one, so a crash leaves either file whole; writes
//! queued while one runs are folded into the newest. A file that cannot be
//! read keeps a copy (`tolerant::backup`) and the Studio starts empty.

use super::reading::{Reader, Reading};
use super::{Data, FILE, unpack, variants};
use crate::world::inventory::Inventory;
use crossbeam_channel::{self as mpsc, Receiver, Sender};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The folder beside the file that holds the pictures the user took of
/// items in the Studio, one `<item id>.png` each: on this computer only,
/// never uploaded (many items allow no change of their inventory picture).
pub const PICTURES_DIR: &str = "outfit_studio_pictures";
/// The side of a picture taken in the Studio.
pub const PICTURE_SIDE: u32 = 256;

#[derive(Default)]
pub struct Store {
    /// Shared with who keeps it past the frame (the window, the reading's
    /// thread, the writer), so that none of them copies it.
    data: Option<Arc<Data>>,
    /// Bumped at every change, for the views that cache what they show.
    revision: u64,
    loaded: Option<Receiver<Data>>,
    writer: Option<Sender<Arc<Data>>>,
    worker: Option<JoinHandle<()>>,
    pictures: Option<PathBuf>,
    /// What the Studio reads of the whole inventory, made again as it or
    /// the data changes (`reading`); behind a lock so that the window, which
    /// holds the Studio only shared, can read it.
    reader: Mutex<Reader>,
}

impl Drop for Store {
    fn drop(&mut self) {
        self.writer.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn path(account: &Path) -> PathBuf {
    account.join(FILE)
}

pub fn picture_path(dir: &Path, item: Uuid) -> PathBuf {
    dir.join(format!("{item}.png"))
}

/// The items that have a picture of their own in `dir`.
pub fn pictures_in(dir: &Path) -> HashSet<Uuid> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashSet::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let path = e.path();
            (path.extension()? == "png").then_some(())?;
            Uuid::parse_str(path.file_stem()?.to_str()?).ok()
        })
        .collect()
}

pub fn read(path: &Path) -> Data {
    let mut data = match std::fs::read(path) {
        Ok(bytes) => match crate::tolerant::from_slice::<Data>(&bytes, FILE) {
            Some(read) => {
                if read.repaired() {
                    crate::tolerant::backup(path);
                }
                read.value
            }
            None => {
                log::warn!("outfit studio: cannot read {FILE}, starting empty");
                crate::tolerant::backup(path);
                Data::default()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Data::default(),
        Err(error) => {
            log::warn!("outfit studio: cannot read {FILE}: {error}");
            Data::default()
        }
    };
    data.sanitize();
    data
}

pub fn write(path: &Path, data: &Data) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(data)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let pictures = Some(path.with_file_name(PICTURES_DIR));
        let (loaded_tx, loaded) = mpsc::bounded(1);
        let (writer, writes) = mpsc::unbounded::<Arc<Data>>();
        let worker = std::thread::Builder::new().name("aurora-outfit-studio".into()).spawn(move || {
            let _ = loaded_tx.send(read(&path));
            while let Ok(mut data) = writes.recv() {
                while let Ok(newer) = writes.try_recv() {
                    data = newer;
                }
                if let Err(error) = write(&path, &data) {
                    log::warn!("outfit studio: cannot save {FILE}: {error}");
                }
            }
        });
        match worker {
            Ok(worker) => Self {
                data: None,
                revision: 0,
                loaded: Some(loaded),
                writer: Some(writer),
                worker: Some(worker),
                pictures,
                reader: Mutex::default(),
            },
            Err(error) => {
                log::warn!("outfit studio: cannot start its storage: {error}");
                Self {
                    data: Some(Arc::default()),
                    revision: 0,
                    loaded: None,
                    writer: None,
                    worker: None,
                    pictures,
                    reader: Mutex::default(),
                }
            }
        }
    }

    /// A store that keeps its data in memory only: the demo's.
    pub fn in_memory(data: Data) -> Self {
        Self {
            data: Some(Arc::new(data)),
            revision: 1,
            loaded: None,
            writer: None,
            worker: None,
            pictures: None,
            reader: Mutex::default(),
        }
    }

    /// The folder of the pictures taken in the Studio; `None` for the
    /// demo's store, whose pictures stay in memory.
    pub fn pictures_dir(&self) -> Option<&Path> {
        self.pictures.as_deref()
    }

    /// Takes the file once the thread has read it; call once a frame.
    pub fn refresh(&mut self) {
        if let Some(data) = self.loaded.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.data = Some(Arc::new(data));
            self.revision += 1;
            self.loaded = None;
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The data, once read: `None` while the file is still loading.
    pub fn data(&self) -> Option<&Data> {
        self.data.as_deref()
    }

    /// `data` to keep past the frame: the same data until the next change.
    pub fn shared(&self) -> Option<Arc<Data>> {
        self.data.clone()
    }

    fn reader(&self) -> MutexGuard<'_, Reader> {
        self.reader.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the reading of the inventory up while the window is open, on a
    /// thread of its own (`Reader::follow`): the last one, none before the
    /// first ends, and when a frame is wanted for a change that waits.
    pub fn follow(
        &self,
        inv: &Inventory,
        worn: (&HashSet<Uuid>, impl FnOnce() -> variants::Body),
        wake: impl FnOnce() + Send + 'static,
    ) -> (Option<Arc<Reading>>, Option<Duration>) {
        let Some(data) = self.data.as_ref() else {
            return (None, None);
        };
        let mut reader = self.reader();
        let again = reader.follow(inv, data, self.revision, worn, wake, Instant::now());
        (reader.last(inv), again)
    }

    /// The window closed (`Reader::unfollow`).
    pub fn unfollow(&self) {
        self.reader().unfollow();
    }

    /// The cards of versions of `inv`, as last read while the window is open
    /// (`Reader::get`); none while the file is still loading.
    pub fn variants(&self, inv: &Inventory) -> Arc<variants::Groups> {
        match self.data.as_ref() {
            Some(data) => Arc::clone(&self.reader().get(inv, data, self.revision).groups),
            None => Arc::default(),
        }
    }

    /// `variants` for a change the user makes: the first reading is waited
    /// for (`Reader::ready`).
    pub fn variants_ready(&self, inv: &Inventory) -> Arc<variants::Groups> {
        match self.data.as_ref() {
            Some(data) => Arc::clone(&self.reader().ready(inv, data, self.revision).groups),
            None => Arc::default(),
        }
    }

    /// The cards of versions of `inv` as it is now, waited for
    /// (`Reader::now`).
    #[cfg(test)]
    pub fn variants_now(&self, inv: &Inventory) -> Arc<variants::Groups> {
        match self.data.as_ref() {
            Some(data) => Arc::clone(&self.reader().now(inv, data, self.revision).groups),
            None => Arc::default(),
        }
    }

    /// What `inv` says of its boxes, as last read while the window is open
    /// (`Reader::get`).
    pub fn boxes(&self, inv: &Inventory) -> Arc<unpack::Index> {
        match self.data.as_ref() {
            Some(data) => Arc::clone(&self.reader().get(inv, data, self.revision).boxes),
            None => Arc::default(),
        }
    }

    /// Changes the data and queues it for saving. Nothing happens before
    /// the file is read, so an early change cannot overwrite it.
    pub fn edit<R>(&mut self, change: impl FnOnce(&mut Data) -> R) -> Option<R> {
        let data = self.data.as_mut()?;
        let before = Arc::clone(data);
        let out = change(Arc::make_mut(data));
        if **data != *before {
            self.revision += 1;
            if let Some(writer) = &self.writer {
                let _ = writer.send(Arc::clone(data));
            }
        } else {
            *data = before;
        }
        Some(out)
    }
}
