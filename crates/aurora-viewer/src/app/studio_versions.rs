//! The user's own versions of a product
//! (`world::outfit_studio::my_versions`), done in the inventory for the
//! Outfit Studio window: a copy made in its own folder, a version renamed,
//! one thrown away. One at a time, each step waiting for the one before.
//!
//! - A copy goes out as the inventory's own copies do: the folders first,
//!   then the items once the server gave the folders their ids
//!   (`NetCommand::FinishInventoryCopies`). Only once the copies are in the
//!   inventory does the window put them on
//!   (`ui::outfit_studio::my_versions`), so that nothing comes off for a
//!   copy that failed.
//! - A rename and a delete are the inventory window's own changes
//!   (`edit_inventory`): its Undo, its locked folders and its listings' rules
//!   hold for them. A version thrown away is taken off by the window first,
//!   and goes to the Trash once nothing of it is worn.
//!
//! What makes no progress for a minute ends with a line under the look. A
//! copy that answers later is still finished, so that no folder is left
//! empty, but is not put on.

use super::*;
use crate::world::inventory::{Inventory, actions as rules};
use crate::world::outfit_studio::my_versions::{self as model, Made, Task};
use aurora_net::inventory::operations::{Mutation, Reply};
use uuid::Uuid;

const TIMEOUT: Duration = Duration::from_secs(60);
/// How long an inventory change that is over may take to show before it
/// counts as refused.
const GRACE: Duration = Duration::from_secs(5);
/// Copies past their time still waited for, the oldest forgotten first.
const LATE_CAP: usize = 4;
/// The Trash (LLFolderType::FT_TRASH).
const FT_TRASH: i32 = 14;

#[derive(Default)]
pub(super) struct Versions {
    job: Option<Job>,
    /// Copies whose time ran out: the request and the folder they go in.
    late: Vec<(Uuid, Uuid)>,
}

struct Job {
    /// The version's name, as the user wrote it.
    name: String,
    since: Instant,
    stage: Stage,
}

#[derive(Debug)]
enum Stage {
    /// The copy on its way: `root` is the version's folder, by the id asked
    /// for, then by the server's.
    Copy { request: Uuid, root: Uuid, originals: Vec<Uuid> },
    /// The copies are made: waiting to see them in the inventory.
    Arrive { folder: Uuid, originals: Vec<Uuid> },
    /// `sent`: since when the change is on its way.
    Rename { folder: Uuid, to: String, sent: Option<Instant> },
    /// Waiting for the version to be off, then for the Trash.
    Delete { folder: Uuid, sent: Option<Instant> },
}

/// What a frame's step asks the app to do.
#[derive(Debug)]
enum Step {
    Wait,
    Fetch(Uuid),
    Edit(Mutation),
    Made(Made),
    Renamed,
    Deleted(Uuid),
    Failed(String),
}

/// What a step reads of the app besides the inventory.
struct Now<'a> {
    at: Instant,
    /// The items worn, the locked folders.
    worn: &'a HashSet<Uuid>,
    protected: &'a HashSet<Uuid>,
    /// No inventory change is on its way.
    ready: bool,
    /// No outfit change is.
    dressed: bool,
}

impl Versions {
    pub(super) fn owns(&self, request: Uuid) -> bool {
        self.late.iter().any(|(r, _)| *r == request)
            || self
                .job
                .as_ref()
                .is_some_and(|job| matches!(job.stage, Stage::Copy { request: r, .. } if r == request))
    }

    /// Ends the job that made no progress for a minute, and says so.
    fn expire(&mut self, now: Instant) -> bool {
        if self
            .job
            .as_ref()
            .is_none_or(|job| now.saturating_duration_since(job.since) <= TIMEOUT)
        {
            return false;
        }
        if let Some(job) = self.job.take() {
            log::warn!("outfit studio: a version made no progress for a minute in stage {:?}", job.stage);
            if let Stage::Copy { request, root, .. } = job.stage {
                if self.late.len() >= LATE_CAP {
                    self.late.remove(0);
                }
                self.late.push((request, root));
            }
        }
        true
    }

    /// One answer of a copy: the command to send next, if any, or why the
    /// copy failed.
    fn answer(
        &mut self,
        inv: &mut Inventory,
        request: Uuid,
        result: Result<Reply, String>,
        now: Instant,
    ) -> Result<Option<NetCommand>, String> {
        if let Some(at) = self.late.iter().position(|(r, _)| *r == request) {
            let (_, root) = self.late.remove(at);
            let reply = match result {
                Ok(reply) => reply,
                Err(reason) => {
                    log::warn!("outfit studio: a late copy failed: {reason}");
                    return Ok(None);
                }
            };
            let folder = apply(inv, &reply, root);
            if reply.copies.is_empty() {
                return Ok(None);
            }
            self.late.push((request, folder));
            return Ok(Some(NetCommand::FinishInventoryCopies { request, reply }));
        }
        let Some(job) = self.job.as_mut() else {
            return Ok(None);
        };
        let Stage::Copy {
            request: asked,
            root,
            originals,
        } = &mut job.stage
        else {
            return Ok(None);
        };
        if *asked != request {
            return Ok(None);
        }
        let reply = match result {
            Ok(reply) => reply,
            Err(reason) => {
                self.job = None;
                return Err(reason);
            }
        };
        job.since = now;
        let folder = apply(inv, &reply, *root);
        if reply.copies.is_empty() {
            let originals = std::mem::take(originals);
            job.stage = Stage::Arrive { folder, originals };
            return Ok(None);
        }
        *root = folder;
        Ok(Some(NetCommand::FinishInventoryCopies { request, reply }))
    }
}

/// A copy's reply in the inventory; the folder the server made for `root`.
fn apply(inv: &mut Inventory, reply: &Reply, root: Uuid) -> Uuid {
    inv.remove(&reply.removed);
    inv.apply(reply.contents.clone());
    inv.created_folders(reply.folders.clone());
    reply.created.get(&root).copied().unwrap_or(root)
}

fn step(inv: &Inventory, job: &Job, now: &Now) -> Step {
    // the change that was sent is over, and nothing came of it
    let refused = |sent: &Instant| now.ready && now.at.saturating_duration_since(*sent) > GRACE;
    match &job.stage {
        Stage::Copy { .. } => Step::Wait,
        Stage::Arrive { folder, originals } => match model::made(inv, *folder, &job.name, originals) {
            Some(made) => Step::Made(made),
            None => Step::Fetch(*folder),
        },
        Stage::Rename { folder, to, sent } => {
            let Some(f) = inv.folders.get(folder) else {
                return Step::Failed(aurora_i18n::tr!("common-folder-not-found").into());
            };
            if f.info.name == *to {
                return Step::Renamed;
            }
            match sent {
                Some(sent) if refused(sent) => Step::Failed(aurora_i18n::tr!("outfit-studio-mine-refused").into()),
                Some(_) => Step::Wait,
                None if !now.ready => Step::Wait,
                None => edit(rules::patch(inv, *folder, aurora_llsd::llsd_map! { "name" => to.as_str() })),
            }
        }
        Stage::Delete { folder, sent } => {
            if !inv.folders.contains_key(folder) || rules::in_type(inv, *folder, FT_TRASH) {
                return Step::Deleted(*folder);
            }
            match sent {
                Some(sent) if refused(sent) => Step::Failed(aurora_i18n::tr!("outfit-studio-mine-refused").into()),
                Some(_) => Step::Wait,
                None if !now.ready || !now.dressed || model::contents(inv, *folder).iter().any(|id| now.worn.contains(id)) => Step::Wait,
                None => match rules::system(inv, FT_TRASH) {
                    Some(trash) => edit(rules::move_selection(inv, &[*folder], trash, now.protected, now.worn)),
                    None => Step::Failed(aurora_i18n::tr!("world-appearance-the-trash-folder-is-unavailable").into()),
                },
            }
        }
    }
}

fn edit(change: Result<Mutation, String>) -> Step {
    match change {
        Ok(change) => Step::Edit(change),
        Err(reason) => Step::Failed(reason),
    }
}

impl App {
    /// What the window asked for a version (`Request::MyVersion`).
    pub(super) fn studio_version(&mut self, task: Task) {
        if self.outfit_studio.versions.job.is_some() {
            self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-wait").into(), true);
            return;
        }
        let since = Instant::now();
        let (name, stage) = match task {
            Task::Make { home, name, items } => {
                let plan = match model::plan(&self.world.inventory, &home, &name, &items) {
                    Ok(plan) => plan,
                    Err(reason) => {
                        self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-failed", reason = reason), true);
                        return;
                    }
                };
                let request = Uuid::new_v4();
                self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-making", name = name.clone()), false);
                // kept before it is sent: the demo's server answers at once
                self.outfit_studio.versions.job = Some(Job {
                    name,
                    since,
                    stage: Stage::Copy {
                        request,
                        root: plan.root,
                        originals: items,
                    },
                });
                self.send(NetCommand::EditInventory {
                    request,
                    change: plan.change,
                });
                return;
            }
            Task::Rename { folder, name } => {
                let to = name.clone();
                (name, Stage::Rename { folder, to, sent: None })
            }
            Task::Delete { folder } => {
                let name = self.world.inventory.folders.get(&folder).map(|f| f.info.name.clone());
                (name.unwrap_or_default(), Stage::Delete { folder, sent: None })
            }
        };
        self.outfit_studio.versions.job = Some(Job { name, since, stage });
    }

    /// One step of the version on its way, once a frame.
    pub(super) fn studio_versions_tick(&mut self, now: Instant) {
        if self.outfit_studio.versions.job.is_none() {
            return;
        }
        if self.outfit_studio.versions.expire(now) {
            self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-timeout").into(), true);
            return;
        }
        let Some(mut job) = self.outfit_studio.versions.job.take() else {
            return;
        };
        if matches!(job.stage, Stage::Copy { .. }) {
            self.outfit_studio.versions.job = Some(job);
            return;
        }
        let worn: HashSet<Uuid> = crate::ui::appearance::items::worn_labels(&self.world).into_keys().collect();
        let next = step(
            &self.world.inventory,
            &job,
            &Now {
                at: now,
                worn: &worn,
                protected: &self.settings.inventory.protected,
                ready: self.inventory_ui.external_edit_ready(),
                dressed: self.appearance_ui.pending.is_none(),
            },
        );
        match next {
            Step::Wait => self.outfit_studio.versions.job = Some(job),
            Step::Fetch(folder) => {
                self.world.inventory.request(folder);
                self.outfit_studio.versions.job = Some(job);
            }
            Step::Edit(change) => {
                if let Stage::Rename { sent, .. } | Stage::Delete { sent, .. } = &mut job.stage {
                    *sent = Some(now);
                }
                job.since = now;
                self.outfit_studio.versions.job = Some(job);
                self.edit_inventory(change, false, Uuid::nil());
            }
            Step::Made(made) => {
                self.world.outfit_studio.edit(|d| d.version_made(&made));
                self.outfit_studio_ui.mine.made = Some(made);
            }
            Step::Renamed => {
                self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-renamed", name = job.name), false);
            }
            Step::Deleted(folder) => {
                self.world.outfit_studio.edit(|d| d.forget_version(folder));
                self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-deleted", name = job.name), false);
            }
            Step::Failed(reason) => {
                log::warn!("outfit studio: a version was not changed: {reason}");
                self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-failed", reason = reason), true);
            }
        }
    }

    /// An answer to a copy of a version (`Versions::owns`).
    pub(super) fn studio_version_result(&mut self, request: Uuid, result: Result<Reply, String>) {
        let next = self
            .outfit_studio
            .versions
            .answer(&mut self.world.inventory, request, result, Instant::now());
        match next {
            Ok(Some(command)) => self.send(command),
            Ok(None) => {}
            Err(reason) => {
                log::warn!("outfit studio: a version was not copied: {reason}");
                self.studio_version_says(aurora_i18n::tr!("outfit-studio-mine-failed", reason = reason), true);
            }
        }
    }

    fn studio_version_says(&mut self, text: String, warn: bool) {
        self.outfit_studio_ui.message = text;
        self.outfit_studio_ui.warn = warn;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::operations::CopyItem;
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32, name: &str) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: name.into(),
                    type_default: kind,
                    version: 1,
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

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type: 6,
                owner: id(500),
                owner_mask: 0x7fff_ffff,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    /// A made-up top with a blue version.
    fn inventory() -> Inventory {
        let mut inv = Inventory {
            owner: id(500),
            root: id(1),
            ..Default::default()
        };
        folder(&mut inv, 1, 0, 8, "My Inventory");
        folder(&mut inv, 2, 1, FT_TRASH, "Trash");
        folder(&mut inv, 10, 1, -1, "Mira Top");
        item(&mut inv, 20, 10, "Mira Top");
        folder(&mut inv, 30, 10, -1, model::FOLDER);
        folder(&mut inv, 31, 30, -1, "Blue");
        item(&mut inv, 40, 31, "Mira Top");
        inv
    }

    fn job(stage: Stage, since: Instant) -> Job {
        Job {
            name: "Blue".into(),
            since,
            stage,
        }
    }

    fn reply(copies: Vec<CopyItem>, created: &[(u128, u128)]) -> Reply {
        Reply {
            contents: Vec::new(),
            folders: Vec::new(),
            moves_queued: false,
            refresh: Vec::new(),
            copies,
            removed: Vec::new(),
            created: created.iter().map(|(asked, made)| (id(*asked), id(*made))).collect(),
        }
    }

    fn copy(n: u128, parent: u128) -> CopyItem {
        CopyItem {
            item: id(n),
            owner: id(500),
            parent: id(parent),
            name: String::new(),
        }
    }

    #[test]
    fn a_copy_waits_for_its_folder_then_for_its_items() {
        let mut inv = inventory();
        let now = Instant::now();
        let stage = Stage::Copy {
            request: id(900),
            root: id(901),
            originals: vec![id(20)],
        };
        let mut versions = Versions {
            job: Some(job(stage, now)),
            late: Vec::new(),
        };
        assert!(versions.owns(id(900)) && !versions.owns(id(902)));
        // the folder is there under the server's id: now its items
        let next = versions.answer(&mut inv, id(900), Ok(reply(vec![copy(20, 31)], &[(901, 31)])), now);
        assert!(matches!(next, Ok(Some(NetCommand::FinishInventoryCopies { request, .. })) if request == id(900)));
        assert!(versions.owns(id(900)));
        let next = versions.answer(&mut inv, id(900), Ok(reply(Vec::new(), &[])), now);
        assert!(matches!(next, Ok(None)));
        let done = versions.job.as_ref().expect("still on its way");
        assert!(matches!(done.stage, Stage::Arrive { folder, .. } if folder == id(31)));
        let none = HashSet::new();
        let app = Now {
            at: now,
            worn: &none,
            protected: &none,
            ready: true,
            dressed: true,
        };
        let Step::Made(made) = step(&inv, done, &app) else {
            panic!("the copy is in the inventory");
        };
        assert_eq!(made.items, vec![(id(20), id(40))]);
    }

    #[test]
    fn a_failed_copy_ends_and_a_late_one_is_finished_but_not_worn() {
        let mut inv = inventory();
        let start = Instant::now();
        let stage = || Stage::Copy {
            request: id(900),
            root: id(901),
            originals: vec![id(20)],
        };
        let mut versions = Versions {
            job: Some(job(stage(), start)),
            late: Vec::new(),
        };
        assert!(versions.answer(&mut inv, id(900), Err("no".into()), start).is_err());
        assert!(versions.job.is_none());
        versions.job = Some(job(stage(), start));
        assert!(!versions.expire(start + TIMEOUT));
        assert!(versions.expire(start + TIMEOUT + Duration::from_secs(1)));
        assert!(versions.job.is_none() && versions.owns(id(900)));
        let next = versions.answer(&mut inv, id(900), Ok(reply(vec![copy(20, 31)], &[(901, 31)])), start);
        assert!(matches!(next, Ok(Some(_))));
        let next = versions.answer(&mut inv, id(900), Ok(reply(Vec::new(), &[])), start);
        assert!(matches!(next, Ok(None)));
        assert!(versions.job.is_none() && !versions.owns(id(900)));
    }

    #[test]
    fn a_version_goes_to_the_trash_once_it_is_off() {
        let mut inv = inventory();
        let now = Instant::now();
        let going = job(
            Stage::Delete {
                folder: id(31),
                sent: None,
            },
            now,
        );
        let none = HashSet::new();
        let worn: HashSet<Uuid> = [id(40)].into_iter().collect();
        let app = |worn, ready| Now {
            at: now,
            worn,
            protected: &none,
            ready,
            dressed: true,
        };
        assert!(matches!(step(&inv, &going, &app(&worn, true)), Step::Wait), "still worn");
        assert!(matches!(step(&inv, &going, &app(&none, false)), Step::Wait), "another change");
        assert!(matches!(step(&inv, &going, &app(&none, true)), Step::Edit(_)));
        if let Some(f) = inv.folders.get_mut(&id(31)) {
            f.info.parent = id(2);
        }
        assert!(matches!(step(&inv, &going, &app(&none, true)), Step::Deleted(f) if f == id(31)));
    }

    #[test]
    fn a_rename_ends_with_the_new_name_or_says_it_was_refused() {
        let mut inv = inventory();
        let start = Instant::now();
        let none = HashSet::new();
        let app = |at| Now {
            at,
            worn: &none,
            protected: &none,
            ready: true,
            dressed: true,
        };
        let naming = |sent| {
            let stage = Stage::Rename {
                folder: id(31),
                to: "Navy".into(),
                sent,
            };
            job(stage, start)
        };
        assert!(matches!(step(&inv, &naming(None), &app(start)), Step::Edit(_)));
        let sent = naming(Some(start));
        assert!(matches!(step(&inv, &sent, &app(start)), Step::Wait));
        assert!(matches!(
            step(&inv, &sent, &app(start + GRACE + Duration::from_secs(1))),
            Step::Failed(_)
        ));
        if let Some(f) = inv.folders.get_mut(&id(31)) {
            f.info.name = "Navy".into();
        }
        assert!(matches!(step(&inv, &sent, &app(start)), Step::Renamed));
    }
}
