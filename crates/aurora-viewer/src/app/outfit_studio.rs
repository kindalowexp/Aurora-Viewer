//! The Outfit Studio window (`ui/outfit_studio.rs`): its changes sent as
//! ordinary outfit changes, the history of what was worn kept as they land
//! and as the outfit changes elsewhere (`world::outfit_studio::history`),
//! the objects of a wear that never arrive asked for again
//! (`world::outfit_studio::follow`), the items that come on counted for the
//! "last worn" and "most worn" sorts, the camera's views of the avatar, and
//! the pictures of items taken in the Studio (kept on this computer only,
//! `world::outfit_studio::store::PICTURES_DIR`), one at a time or in one go
//! through every worn piece without a picture
//! (`world::outfit_studio::photo_batch`).
use super::*;
use crate::world::outfit_studio::{self as studio, inventory as studio_inv, store};
use std::collections::HashMap;
use uuid::Uuid;

/// Pictures read from disk that one frame takes in.
const PHOTOS_A_FRAME: usize = 8;

/// An item's photo mode. It stays up until the picture is saved, so that
/// a photo that could not be drawn or saved says why in its bar and can
/// be taken again from the same framing.
struct Framing {
    item: Uuid,
    /// The shape editor's group that frames the item's place.
    group: usize,
    /// The camera before the photo mode, put back after it.
    camera: Camera,
    /// Why the last photo failed, until the next one is taken.
    error: String,
}

#[derive(Default)]
pub(super) struct Studio {
    /// The worn originals last counted, and the inventory generation they
    /// were read at.
    seen: Option<(u64, HashSet<Uuid>)>,
    /// The objects of the last changes, followed until they are on or off.
    arrivals: studio::follow::Arrivals,
    /// The camera before the Studio moved it, put back when it closes.
    camera: Option<Camera>,
    photos: HashMap<Uuid, egui::TextureHandle>,
    /// The items with a picture on disk, read once the window opens.
    on_disk: Option<HashSet<Uuid>>,
    /// The pictures being read from disk.
    reading: super::studio_photos::Photos,
    /// The picture being taken: its item, whether the photo has started.
    /// Once drawn, it is saved on a thread of its own (`done`).
    photo: Option<(Uuid, bool)>,
    /// The photo mode of an item, the window set aside while the user
    /// frames it.
    framing: Option<Framing>,
    done: Option<crossbeam_channel::Receiver<(Uuid, Result<image::RgbaImage, String>)>>,
    /// The photos in one go: the worn pieces without a picture, framed and
    /// photographed one after another in a photo mode that stays up from
    /// one to the next (`studio_batch_next`).
    batch: Option<studio::photo_batch::Batch>,
    /// Keeps the history in step with what is worn (`keep_studio_history`).
    recorder: studio::history::Recorder,
    /// A version of the user's own on its way to or from the inventory
    /// (`app::studio_versions`).
    pub(super) versions: super::studio_versions::Versions,
}

/// The Studio window the Front, Side and Back views step aside from
/// (`camera::beside_editor`): drawn inside the viewer's window and over
/// the middle of the view, where the avatar stands. `None`, and the camera
/// aims straight at the avatar, for a window sent outside the viewer's
/// (`outside`: egui still holds the rect it had inside, which covers
/// nothing now), one never drawn, or one off to a side or folded to its
/// title bar.
fn covering_window(outside: bool, viewport: egui::Rect, window: Option<egui::Rect>) -> Option<egui::Rect> {
    let window = window.filter(|_| !outside)?;
    // the avatar's spot: the middle band `beside_editor` keeps clear, and
    // the middle half of the height, where the body is
    let spot = egui::Rect::from_center_size(viewport.center(), egui::vec2(viewport.width() * 0.3, viewport.height() * 0.5));
    (window.intersects(spot) && window.width() > 0.0 && window.height() > 0.0).then_some(window)
}

/// The shape editor's framing of the part a place dresses: the start of a
/// photo, which the user moves from.
fn photo_group(place: studio::board::Place) -> usize {
    match place {
        studio::board::Place::Hair => 1,
        studio::board::Place::Top | studio::board::Place::Jewelry => 7,
        studio::board::Place::Bottom | studio::board::Place::Shoes | studio::board::Place::Stockings => 8,
        // the underwear shows from the chest to the hips: the whole body
        _ => 0,
    }
}

impl App {
    pub(super) fn outfit_studio_window(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        if std::mem::take(&mut self.appearance_ui.open_studio) {
            ui::widgets::open_floater(ctx, ui::outfit_studio::WINDOW, &mut self.panels.outfit_studio);
        }
        self.count_worn_for_studio();
        self.follow_studio_wear();
        self.keep_studio_history();
        self.studio_versions_tick(Instant::now());
        self.studio_photos_in();
        if self.alpha_painting() {
            crate::outside::hold(ctx, p, egui::Id::unique(ui::outfit_studio::WINDOW), crate::outside::Kept::Photo);
            self.alpha_paint_panel(ctx, p);
            return;
        }
        if self.panels.outfit_studio && self.outfit_studio.framing.is_some() {
            // the Studio is not drawn while its photo mode frames the item:
            // sent outside the viewer's window, it stays there, paused,
            // instead of being let go and opening inside again after the photo
            crate::outside::hold(ctx, p, egui::Id::unique(ui::outfit_studio::WINDOW), crate::outside::Kept::Photo);
            self.studio_photo_mode(ctx, p);
            return;
        }
        let mut open = self.panels.outfit_studio;
        if open && self.outfit_studio.on_disk.is_none() {
            self.outfit_studio.on_disk = Some(self.world.outfit_studio.pictures_dir().map(store::pictures_in).unwrap_or_default());
        }
        if open {
            self.studio_ao_sets();
        }
        let busy = self.appearance_ui.pending.is_some();
        let empty = HashSet::new();
        let pics = ui::outfit_studio::Pics {
            images: &self.ui_images,
            photos: &self.outfit_studio.photos,
            on_disk: self.outfit_studio.on_disk.as_ref().unwrap_or(&empty),
            photo_busy: self.outfit_studio.photo.is_some(),
        };
        let requests = ui::outfit_studio::show(ctx, p, &mut self.world, &mut self.outfit_studio_ui, &mut open, &pics, busy);
        self.panels.outfit_studio = open;
        for request in requests {
            self.outfit_studio_request(request);
        }
        if !self.appearance_ui.message.is_empty() && self.panels.outfit_studio {
            self.outfit_studio_ui.message.clone_from(&self.appearance_ui.message);
            self.outfit_studio_ui.warn = true;
        }
        if !open {
            self.outfit_studio.photo = None;
            self.outfit_studio.framing = None;
            self.outfit_studio.batch = None;
            if let Some(camera) = self.outfit_studio.camera.take() {
                self.camera = camera;
            }
        }
    }

    fn outfit_studio_request(&mut self, request: ui::outfit_studio::Request) {
        let points = self.world.outfit_attachment_points();
        let worn = studio_inv::worn(&self.world.inventory, &points);
        let now = ui::outfit_studio::now();
        self.appearance_ui.message.clear();
        match request {
            ui::outfit_studio::Request::Change { action, label } => {
                // the moment is kept before the wear forgets what the last
                // one is still missing
                let inv = &self.world.inventory;
                let missing = &self.outfit_studio_ui.missing;
                let seen = studio::history::Seen {
                    worn: &worn,
                    at: now,
                    weigh: &|w: &studio::WornItem| studio::history::weigh(inv, missing, w),
                };
                let recorder = &mut self.outfit_studio.recorder;
                self.world
                    .outfit_studio
                    .edit(|d| recorder.change(d, inv, seen, &action, &label, Instant::now()));
                self.wear_from_studio(action);
            }
            ui::outfit_studio::Request::Back { action, to } => {
                let inv = &self.world.inventory;
                let missing = &self.outfit_studio_ui.missing;
                let seen = studio::history::Seen {
                    worn: &worn,
                    at: now,
                    weigh: &|w: &studio::WornItem| studio::history::weigh(inv, missing, w),
                };
                let recorder = &mut self.outfit_studio.recorder;
                self.world.outfit_studio.edit(|d| recorder.back(d, seen, to, Instant::now()));
                if let Some(action) = action {
                    self.wear_from_studio(action);
                }
            }
            ui::outfit_studio::Request::Plain(action) => self.wear_from_studio(action),
            ui::outfit_studio::Request::RetryMissing => self.outfit_studio.arrivals.again(Instant::now()),
            ui::outfit_studio::Request::Camera(view) => {
                self.studio_camera(0, super::alpha_paint::view_turn(view), true);
            }
            ui::outfit_studio::Request::Photo { item, place } => {
                // one photo at a time, until the last one is saved
                if self.studio_photo_busy() {
                    return;
                }
                let group = photo_group(place);
                self.outfit_studio.framing = Some(Framing {
                    item,
                    group,
                    camera: self.camera.clone(),
                    error: String::new(),
                });
                self.studio_camera(group, 0.0, false);
            }
            ui::outfit_studio::Request::PhotoAll(pieces) => {
                if self.studio_photo_busy() {
                    return;
                }
                self.outfit_studio.batch = studio::photo_batch::Batch::new(pieces, Instant::now());
                self.studio_batch_next();
            }
            ui::outfit_studio::Request::ForgetPhoto(item) => {
                self.outfit_studio.photos.remove(&item);
                self.outfit_studio.reading.forget(item);
                if let Some(on_disk) = self.outfit_studio.on_disk.as_mut() {
                    on_disk.remove(&item);
                }
                if let Some(dir) = self.world.outfit_studio.pictures_dir() {
                    let path = store::picture_path(dir, item);
                    if let Err(error) = std::fs::remove_file(&path)
                        && error.kind() != std::io::ErrorKind::NotFound
                    {
                        log::warn!("outfit studio: cannot remove a picture: {error}");
                    }
                }
            }
            ui::outfit_studio::Request::DrawAlpha(card) => {
                if !self.studio_photo_busy() {
                    let group = card.as_ref().map_or(0, |card| photo_group(card.place));
                    self.alpha_paint_start(card, group);
                }
            }
            ui::outfit_studio::Request::AoSet(name) => self.studio_ao_set(&name),
            ui::outfit_studio::Request::MyVersion(task) => self.studio_version(task),
        }
    }

    /// The AO sets' names, in the order the AO window lists them, for the
    /// AO set a base brings along (`ui::outfit_studio::bases`); a name two
    /// sets share is listed once. Given again only when they changed.
    fn studio_ao_sets(&mut self) {
        let sets = match self.settings.ao.accounts.get(&self.world.agent_id) {
            Some(account) => account.ordered(&self.ao_catalog.sets),
            None => self.ao_catalog.sets.iter().collect(),
        };
        let mut names: Vec<&str> = Vec::with_capacity(sets.len());
        for set in sets {
            if !names.contains(&set.name.as_str()) {
                names.push(&set.name);
            }
        }
        if self.outfit_studio_ui.ao_sets.iter().map(String::as_str).ne(names.iter().copied()) {
            self.outfit_studio_ui.ao_sets = names.into_iter().map(str::to_owned).collect();
        }
    }

    /// Plays the AO set named `name`, the first of that name in the AO
    /// window's order, as its "Use" button does (`ui::ao`): the account's
    /// selected set, which the AO follows from the next frame on, kept in
    /// the settings. A set that is gone leaves the AO as it is.
    fn studio_ao_set(&mut self, name: &str) {
        let account = self.settings.ao.accounts.entry(self.world.agent_id).or_default();
        let Some(id) = account
            .ordered(&self.ao_catalog.sets)
            .into_iter()
            .find(|set| set.name == name)
            .map(|set| set.id)
        else {
            return;
        };
        if account.selected != id {
            account.selected = id;
            self.apply_ao_action(crate::ui::ao::Action::Preferences);
        }
    }

    /// Frames our avatar with the shape editor's framing of `group` (0: the
    /// whole body), turned `turn` around it from the front, beside the
    /// window or, for a photo, in the middle of the screen (the square a
    /// photo takes); the camera before it is put back when the window closes.
    pub(super) fn studio_camera(&mut self, group: usize, turn: f32, beside: bool) {
        let turned = self.avatar_turned();
        let Some((eye, target)) = crate::shape_editor::camera::view(&self.world, &self.scene, group, self.camera.fov_y, turned) else {
            return;
        };
        if self.outfit_studio.camera.is_none() {
            self.outfit_studio.camera = Some(self.camera.clone());
        }
        let eye = target + glam::Quat::from_rotation_z(turn) * (eye - target);
        let window_id = egui::Id::unique(ui::outfit_studio::WINDOW);
        let viewport = self.egui_ctx.content_rect();
        // egui keeps the rect the window last had inside the viewer's window
        // after it was sent outside: only a window drawn inside counts
        let window = egui::AreaState::load(&self.egui_ctx, window_id).map(|area| area.rect());
        let (eye, target) = covering_window(crate::outside::wanted(&self.egui_ctx, window_id), viewport, window)
            .filter(|_| beside)
            .map(|window| crate::shape_editor::camera::beside_editor((eye, target), self.camera.fov_y, viewport, window))
            .unwrap_or((eye, target));
        self.camera
            .set_appearance_view(eye, target, &mut self.world.agent, &self.settings.camera);
    }

    /// The body worn now, as the cards read it, the viewer's bridge left out.
    pub(super) fn studio_body(&self) -> studio::variants::Body {
        let inv = &self.world.inventory;
        let points = self.world.outfit_attachment_points();
        let worn: Vec<studio::ItemInfo> = studio_inv::wearing(inv, &points, &self.outfit_studio_ui.moving)
            .iter()
            .filter(|w| !crate::world::appearance::is_bridge(inv, w.item))
            .filter_map(|w| studio_inv::item_info(inv, w.item))
            .collect();
        studio::fit::worn_shape(&worn)
    }

    /// An item's photo mode, the window set aside: the viewfinder, the
    /// item's name and the shutter (`ui::outfit_studio::photo_mode`), busy
    /// while the photo is drawn and saved. In a run of photos in one go,
    /// each photo also takes itself once the camera has come to rest, and
    /// Skip and Stop move the run on or end it.
    fn studio_photo_mode(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        let Some(framing) = &self.outfit_studio.framing else {
            return;
        };
        let (item, group) = (framing.item, framing.group);
        let name = self.world.inventory.items.get(&item).map(|i| i.name.clone()).unwrap_or_default();
        let taking = self.outfit_studio.photo.is_some() || self.outfit_studio.done.is_some();
        let now = Instant::now();
        // in a run, the photo takes itself once the camera has come to rest
        // on the piece
        let (eye, target) = (self.camera.position, self.camera.target);
        let arrived = !taking
            && self
                .outfit_studio
                .batch
                .as_mut()
                .is_some_and(|batch| batch.settled(eye, target, now));
        let asked = ui::outfit_studio::photo_mode(ctx, p, &name, taking, &framing.error, self.outfit_studio.batch.as_ref());
        match asked {
            Some(ui::outfit_studio::PhotoAction::Take) => self.take_studio_photo(item),
            Some(ui::outfit_studio::PhotoAction::Reframe) => {
                if let Some(batch) = self.outfit_studio.batch.as_mut() {
                    batch.reframed(now);
                }
                self.studio_camera(group, 0.0, false);
            }
            Some(ui::outfit_studio::PhotoAction::Cancel | ui::outfit_studio::PhotoAction::Stop) => {
                if self.outfit_studio.batch.is_some() {
                    self.end_studio_batch(None);
                } else {
                    self.end_studio_photo_mode();
                }
            }
            Some(ui::outfit_studio::PhotoAction::Skip) => {
                if let Some(batch) = self.outfit_studio.batch.as_mut() {
                    batch.skip(now);
                }
                self.studio_batch_next();
            }
            None if arrived => self.take_studio_photo(item),
            None => {}
        }
    }

    /// The photo of the framed `item` starts at the next poll
    /// (`poll_studio_photo`), the last failure's words cleared.
    fn take_studio_photo(&mut self, item: Uuid) {
        if let Some(framing) = &mut self.outfit_studio.framing {
            framing.error.clear();
        }
        self.outfit_studio.photo = Some((item, false));
    }

    /// A photo is being framed, drawn or saved, alone or in a run: the
    /// next one waits for it.
    fn studio_photo_busy(&self) -> bool {
        self.outfit_studio.photo.is_some()
            || self.outfit_studio.framing.is_some()
            || self.outfit_studio.done.is_some()
            || self.outfit_studio.batch.is_some()
    }

    /// Frames the run's piece in the photo mode as a single photo frames
    /// it; a piece no longer worn, or an object no longer on its point, is
    /// passed over as skipped. The camera from before the run stays the one
    /// put back at its end. Through every piece, the run ends.
    fn studio_batch_next(&mut self) {
        if self.outfit_studio.batch.is_none() {
            return;
        }
        let camera = self
            .outfit_studio
            .framing
            .as_ref()
            .map_or_else(|| self.camera.clone(), |framing| framing.camera.clone());
        let points = self.world.outfit_attachment_points();
        let worn: HashSet<Uuid> = studio_inv::wearing(&self.world.inventory, &points, &self.outfit_studio_ui.moving)
            .into_iter()
            .map(|w| w.item)
            .collect();
        let inv = &self.world.inventory;
        let on = |item: Uuid| {
            worn.contains(&item) && (inv.items.get(&item).is_none_or(|it| it.asset_type != studio::AT_OBJECT) || points.contains_key(&item))
        };
        let now = Instant::now();
        let piece = loop {
            let Some(batch) = self.outfit_studio.batch.as_mut() else {
                return;
            };
            match batch.current() {
                None => break None,
                Some((item, place)) if on(item) => break Some((item, place)),
                Some(_) => batch.skip(now),
            }
        };
        let Some((item, place)) = piece else {
            self.end_studio_batch(None);
            return;
        };
        let group = photo_group(place);
        self.outfit_studio.framing = Some(Framing {
            item,
            group,
            camera,
            error: String::new(),
        });
        self.studio_camera(group, 0.0, false);
    }

    /// A photo of the run failed (`error` says why): noted, and the run
    /// goes on with the next piece, unless its photos keep failing.
    fn studio_batch_failed(&mut self, error: String) {
        let Some(batch) = self.outfit_studio.batch.as_mut() else {
            return;
        };
        if batch.fail(Instant::now()) {
            self.end_studio_batch(Some(error));
        } else {
            self.studio_batch_next();
        }
    }

    /// The run ends: back to the window, the camera where it was before
    /// it, and the line under the board says what came of it ("Took 9
    /// photos, 1 failed, 2 skipped."), then why its photos stopped when
    /// they kept failing (`error`).
    fn end_studio_batch(&mut self, error: Option<String>) {
        let Some(batch) = self.outfit_studio.batch.take() else {
            return;
        };
        self.end_studio_photo_mode();
        let done = batch.summary();
        let mut message = aurora_i18n::tr!(
            "outfit-studio-photos-done",
            taken = done.taken,
            failed = done.failed,
            skipped = done.skipped,
            left = done.left
        );
        if let Some(error) = error {
            message.push(' ');
            message.push_str(&error);
        }
        log::info!(
            "outfit studio: photos in one go: {} taken, {} failed, {} skipped, {} left",
            done.taken,
            done.failed,
            done.skipped,
            done.left
        );
        self.outfit_studio_ui.message = message;
        self.outfit_studio_ui.warn = done.failed > 0;
    }

    /// Back to the window, the camera where it was before the photo mode.
    fn end_studio_photo_mode(&mut self) {
        if let Some(framing) = self.outfit_studio.framing.take() {
            self.camera = framing.camera;
        }
    }

    /// Whether the photo mode takes this press (Enter takes, Escape
    /// cancels), asked before the world's bindings and the nearby chat see
    /// it: Enter does not also open the chat, Escape does not also put the
    /// camera being framed back behind the avatar.
    pub(super) fn studio_photo_takes_key(&self, code: winit::keyboard::KeyCode, mods: crate::keybinds::Mods) -> bool {
        self.panels.outfit_studio && self.outfit_studio.framing.is_some() && ui::outfit_studio::photo_takes_key(&self.egui_ctx, code, mods)
    }

    /// Every frame: the picture of an item starts once "Take photo" is
    /// pressed and no other photo is being drawn.
    pub(super) fn poll_studio_photo(&mut self, renderer: &aurora_render::Renderer) {
        let Some((item, started)) = self.outfit_studio.photo else {
            return;
        };
        if self.snapshots.drawing() || self.inventory_images.photo.is_some() {
            return;
        }
        if started {
            // the job ended without a picture: the photo mode says so and
            // stays, to try again; a run goes on with its next piece
            self.outfit_studio.photo = None;
            if self.outfit_studio.batch.is_some() {
                self.studio_batch_failed(aurora_i18n::tr!("photo-draw-failed").to_string());
            } else if let Some(framing) = &mut self.outfit_studio.framing {
                framing.error = aurora_i18n::tr!("photo-draw-failed").into();
            }
        } else {
            self.outfit_studio.photo = Some((item, true));
            self.photo_job(super::snapshot::Purpose::StudioItem(item), renderer);
        }
    }

    /// The photo of an item, drawn: made square and small on a thread of its
    /// own, written to the pictures' folder, then shown. The photo mode
    /// stays, busy, until it is saved (`studio_photos_in`).
    pub(super) fn studio_photo_drawn(&mut self, item: Uuid, (w, h): (u32, u32), pixels: Vec<u8>) {
        self.outfit_studio.photo = None;
        let dir = self.world.outfit_studio.pictures_dir().map(std::path::Path::to_path_buf);
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.outfit_studio.done = Some(rx);
        std::thread::spawn(move || {
            let result = image::RgbaImage::from_raw(w, h, pixels)
                .filter(|image| image.width() > 0 && image.height() > 0)
                .ok_or_else(|| aurora_i18n::tr!("photo-draw-failed").to_string())
                .map(|image| {
                    let edge = image.width().min(image.height());
                    let crop =
                        image::imageops::crop_imm(&image, (image.width() - edge) / 2, (image.height() - edge) / 2, edge, edge).to_image();
                    image::imageops::resize(
                        &crop,
                        store::PICTURE_SIDE,
                        store::PICTURE_SIDE,
                        image::imageops::FilterType::Lanczos3,
                    )
                })
                .and_then(|image| {
                    if let Some(dir) = dir {
                        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                        image.save(store::picture_path(&dir, item)).map_err(|e| e.to_string())?;
                    }
                    Ok(image)
                });
            let _ = tx.send((item, result));
        });
    }

    /// The pictures finished on their thread, and those the window asks to
    /// read from disk, a few a frame.
    fn studio_photos_in(&mut self) {
        let saved = self.outfit_studio.done.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(saved) => Some(saved),
            Err(crossbeam_channel::TryRecvError::Empty) => None,
            // the thread ended without a word: the photo mode must not
            // stay busy for ever
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                Some((Uuid::nil(), Err(aurora_i18n::tr!("photo-draw-failed").to_owned())))
            }
        });
        if let Some((item, result)) = saved {
            self.outfit_studio.done = None;
            match result {
                Ok(image) if self.outfit_studio.batch.is_some() => {
                    // saved: the run frames its next piece
                    self.studio_photo_texture(item, &image);
                    self.outfit_studio.on_disk.get_or_insert_with(HashSet::new).insert(item);
                    if let Some(batch) = self.outfit_studio.batch.as_mut() {
                        batch.taken(Instant::now());
                    }
                    self.studio_batch_next();
                }
                Ok(image) => {
                    // saved: back to the window, which shows it
                    self.end_studio_photo_mode();
                    self.studio_photo_texture(item, &image);
                    self.outfit_studio.on_disk.get_or_insert_with(HashSet::new).insert(item);
                    let name = self.world.inventory.items.get(&item).map(|i| i.name.clone()).unwrap_or_default();
                    self.outfit_studio_ui.message = aurora_i18n::tr!("outfit-studio-msg-photo-done", name = name);
                    self.outfit_studio_ui.warn = false;
                }
                Err(error) => {
                    log::warn!("outfit studio: picture not saved: {error}");
                    let message = aurora_i18n::tr!("outfit-studio-msg-photo-failed", error = error);
                    // the photo mode says why in its bar, to try again;
                    // closed meanwhile, the window's line says it; a run
                    // goes on with its next piece
                    if self.outfit_studio.batch.is_some() {
                        self.studio_batch_failed(message);
                    } else if let Some(framing) = self.outfit_studio.framing.as_mut() {
                        framing.error = message;
                    } else {
                        self.outfit_studio_ui.message = message;
                        self.outfit_studio_ui.warn = true;
                    }
                }
            }
        }
        for taken in 1..=PHOTOS_A_FRAME {
            let Some((item, read)) = self.outfit_studio.reading.next() else {
                break;
            };
            match read {
                Ok(pixels) => self.studio_photo_pixels(item, pixels),
                Err(error) => {
                    log::warn!("outfit studio: cannot read a picture: {error}");
                    if let Some(on_disk) = self.outfit_studio.on_disk.as_mut() {
                        on_disk.remove(&item);
                    }
                }
            }
            if taken == PHOTOS_A_FRAME {
                // the others on the next frame
                self.egui_ctx.request_repaint();
            }
        }
        if self.outfit_studio_ui.wanted_photos.is_empty() {
            return;
        }
        let wanted = std::mem::take(&mut self.outfit_studio_ui.wanted_photos);
        let Some(dir) = self.world.outfit_studio.pictures_dir() else {
            return;
        };
        for item in wanted {
            if !self.outfit_studio.photos.contains_key(&item) {
                let ctx = self.egui_ctx.clone();
                self.outfit_studio.reading.ask(dir, item, move || ctx.request_repaint());
            }
        }
    }

    fn studio_photo_texture(&mut self, item: Uuid, image: &image::RgbaImage) {
        self.outfit_studio.reading.forget(item);
        self.studio_photo_pixels(item, super::studio_photos::colors(image));
    }

    fn studio_photo_pixels(&mut self, item: Uuid, pixels: egui::ColorImage) {
        let texture = self
            .egui_ctx
            .load_texture(format!("outfit-studio-{item}"), pixels, egui::TextureOptions::LINEAR);
        self.outfit_studio.photos.insert(item, texture);
    }

    /// A change of the Studio, its objects followed until they are on (or
    /// off). One that changes nothing worn (a look saved) is only sent.
    pub(super) fn wear_from_studio(&mut self, action: crate::world::appearance::Action) {
        let before = self.appearance_ui.pending;
        self.apply_appearance_action(action.clone());
        let Some((request, true)) = self.appearance_ui.pending.filter(|_| before.is_none()) else {
            return;
        };
        self.outfit_studio_ui.missing.clear();
        // the objects this change asks for, without those RLVa kept out
        let wear: Vec<(Uuid, u8)> = self.appearance_ui.attachments.iter().map(|a| (a.item_id, a.point)).collect();
        let on_way = self.outfit_studio.arrivals.moving().coming;
        let on = self
            .world
            .outfit_attachment_points()
            .into_keys()
            .chain(on_way.into_iter().map(|(id, _)| id));
        let off = studio::follow::taken_off(&self.world.inventory, &action, on, &wear);
        self.outfit_studio.arrivals.sent(request, wear, off);
    }

    /// The outfit write `request` was refused: its change never was.
    pub(super) fn studio_wear_refused(&mut self, request: Uuid) {
        self.outfit_studio.arrivals.refused(request);
    }

    /// The objects of the last changes that have not arrived: asked for
    /// again, added on their point, once the wear has gone quiet; listed in
    /// the window after the last try. One that arrives after a later change
    /// took it off is taken off.
    fn follow_studio_wear(&mut self) {
        if !self.outfit_studio.arrivals.idle() {
            let points = self.world.outfit_attachment_points();
            let step = self
                .outfit_studio
                .arrivals
                .step(self.appearance_ui.pending, &points, Instant::now());
            self.studio_wear_step(step);
        }
        self.outfit_studio_ui.moving = self.outfit_studio.arrivals.moving();
    }

    fn studio_wear_step(&mut self, step: studio::follow::Step) {
        match step {
            studio::follow::Step::Wait => {}
            studio::follow::Step::Done => self.outfit_studio_ui.missing.clear(),
            studio::follow::Step::TakeOff(items) => {
                log::info!("outfit studio: {} objects arrived after they were taken off", items.len());
                self.wear_from_studio(crate::world::appearance::Action::RemoveItems(items));
            }
            studio::follow::Step::Retry(missing) => {
                let action = crate::world::appearance::Action::Force {
                    remove: Vec::new(),
                    wear: missing
                        .iter()
                        .map(|(item, point)| crate::world::appearance::WearRequest {
                            item: *item,
                            replace: false,
                            point: *point,
                        })
                        .collect(),
                };
                let requests = crate::world::appearance::attachments_for_action(&self.world.inventory, self.world.agent_id, &action);
                log::info!(
                    "outfit studio: {} objects of the last wear did not arrive, asked again",
                    requests.len()
                );
                if !requests.is_empty() {
                    self.send(NetCommand::RezAttachments(requests));
                }
            }
            studio::follow::Step::GiveUp(missing) => {
                if self.outfit_studio_ui.missing != missing {
                    log::warn!(
                        "outfit studio: {} objects of the last wear still missing after the retries",
                        missing.len()
                    );
                    self.outfit_studio_ui.missing = missing;
                }
            }
        }
    }

    /// Every frame, the window open or not: the history follows what is worn
    /// (`studio::history::Recorder`). A change of the Studio's own is checked
    /// once it has landed; one made elsewhere (the inventory, a folder worn)
    /// gets its moment once the outfit has been still. Nothing is looked at
    /// while a wear is on its way, nor before the login's outfit and the
    /// inventory are there.
    fn keep_studio_history(&mut self) {
        if self.world.outfit_studio.data().is_none() {
            return;
        }
        let following = self.outfit_studio.arrivals.following();
        let loading = !self.world.outfit.is_done() || (self.outfit_studio.recorder.first() && !self.world.inventory.background_idle);
        let now = Instant::now();
        let unlinked = self.outfit_studio.recorder.on_way()
            && self.outfit_studio.seen.as_ref().is_some_and(|(_, linked)| {
                self.outfit_studio
                    .recorder
                    .unlinked(linked, &self.world.outfit_attachment_points(), now)
            });
        let busy = self.appearance_ui.pending.is_some() || following || loading || unlinked;
        if self.outfit_studio.recorder.due(busy, now) {
            let points = self.world.outfit_attachment_points();
            let inv = &self.world.inventory;
            let missing = &self.outfit_studio_ui.missing;
            let worn = studio_inv::worn(inv, &points);
            let seen = studio::history::Seen {
                worn: &worn,
                at: ui::outfit_studio::now(),
                weigh: &|w: &studio::WornItem| studio::history::weigh(inv, missing, w),
            };
            let recorder = &mut self.outfit_studio.recorder;
            self.world.outfit_studio.edit(|d| recorder.settle(d, seen, now));
        }
        self.outfit_studio_ui.history_on_way = self.outfit_studio.recorder.on_way() || following;
    }

    /// Counts the originals that came on since the last look, once the
    /// inventory changed; the first look after login only takes the baseline.
    /// A fully read inventory also lets the Studio forget what is gone.
    fn count_worn_for_studio(&mut self) {
        if self.world.outfit_studio.data().is_none() {
            return;
        }
        let generation = self.world.inventory.generation;
        if self.outfit_studio.seen.as_ref().is_some_and(|(g, _)| *g == generation) {
            return;
        }
        let points = self.world.outfit_attachment_points();
        let now: HashSet<Uuid> = studio_inv::worn(&self.world.inventory, &points)
            .into_iter()
            .map(|w| w.item)
            .collect();
        let came_on: Vec<Uuid> = match &self.outfit_studio.seen {
            Some((_, before)) => now.difference(before).copied().collect(),
            None => Vec::new(),
        };
        if self.outfit_studio.seen.as_ref().is_none_or(|(_, before)| *before != now) {
            self.outfit_studio.recorder.moved(Instant::now());
        }
        let at = ui::outfit_studio::now();
        if !came_on.is_empty() {
            self.world.outfit_studio.edit(|d| d.note_worn(came_on, at));
        }
        if self.world.inventory.background_idle {
            // asked of the inventory itself, and edited only when it changes
            // anything: the edit copies and compares the whole data, at each
            // change of the inventory
            let inv = &self.world.inventory;
            let exists = |id: Uuid| inv.items.contains_key(&id);
            if self
                .world
                .outfit_studio
                .data()
                .is_some_and(|d| studio::cache::forget_changes(d, exists, at))
            {
                self.world.outfit_studio.edit(|d| d.forget_missing(exists, at));
            }
        }
        self.outfit_studio.seen = Some((generation, now));
    }

    /// `AURORA_DEMO_OUTFIT_STUDIO=1|looks|categories|icons|history|intro|products|product|product-hair|product-kit|unpackers|locked|menu|version|pictures|detached|alpha`:
    /// the Outfit Studio over the Appearance demo's outfits and items, its
    /// data kept in memory only: the silver ring a favourite, the boots put
    /// on the shoes by hand, two moments in the history, the Cop and Neurolab
    /// looks marked as base outfits (`bases`). `looks` opens the wardrobe on
    /// the saved looks, `categories` on the categories and rules, `icons` on
    /// the extra icons, `history` the history large over the look; `intro` keeps
    /// the first-run help up, which the other modes start with dismissed.
    /// The modes from `products` on add made-up products
    /// (`world::outfit_studio::demo`): their cards, a card's pick panel or
    /// menu open, the unpacked boxes, the locks of the hair and the dress
    /// lit, whole outfits whose pieces share one picture, or the window
    /// outside the viewer's with the Side view chosen. `alpha` draws an
    /// alpha on the avatar for its jacket (`app::alpha_paint`).
    pub(super) fn demo_outfit_studio(&mut self) {
        let Ok(mode) = std::env::var("AURORA_DEMO_OUTFIT_STUDIO") else {
            return;
        };
        let outfit = std::env::var_os("AURORA_DEMO_APPEARANCE").is_none() && std::env::var_os("AURORA_DEMO_WEARABLE_FAVORITES").is_none();
        if outfit {
            crate::world::appearance::seed_demo(&mut self.world.inventory, self.world.agent_id);
        }
        if !matches!(
            mode.as_str(),
            "1" | "looks" | "outfits" | "categories" | "icons" | "history" | "intro"
        ) {
            studio::demo::seed(&mut self.world.inventory, self.world.agent_id);
        }
        if mode == "pictures" {
            let pieces = studio::demo::seed_outfits(&mut self.world.inventory, self.world.agent_id);
            for (item, outfit) in pieces {
                self.studio_photo_texture(item, &demo_outfit_picture(outfit));
            }
        }
        if outfit {
            for cmd in
                crate::world::appearance::sync_commands(&self.world.inventory, self.world.agent_id, &self.world.outfit_attachment_items())
            {
                self.send(cmd);
            }
        }
        let id = Uuid::from_u128;
        let mut data = studio::Data {
            intro_seen: mode != "intro",
            ..Default::default()
        };
        data.set_favorite(id(719), true);
        data.set_place(id(720), Some(studio::board::Place::Shoes));
        data.add_category("Party", None);
        data.set_base(id(703), true);
        data.set_base(id(704), true);
        // what is worn now, and before it the same outfit without its last
        // piece: something to undo
        let worn = studio_inv::worn(&self.world.inventory, &self.world.outfit_attachment_points());
        let now = ui::outfit_studio::now();
        let before = &worn[..worn.len().saturating_sub(1)];
        data.push_history(studio_inv::snapshot(before, "", now - 1800));
        data.push_history(studio_inv::snapshot(&worn, "Neurolab", now - 600));
        if mode == "locked" {
            data.view.add_places.insert(studio::board::Place::Dress);
        }
        self.world.outfit_studio = studio::store::Store::in_memory(data);
        self.outfit_studio_ui.demo(&mode);
        self.panels.outfit_studio = true;
        self.panels.perf = false;
        if mode == "alpha" {
            self.demo_alpha_paint();
        }
        if mode == "detached" {
            crate::outside::want(&self.egui_ctx, egui::Id::unique(ui::outfit_studio::WINDOW), true);
            self.outfit_studio_request(ui::outfit_studio::Request::Camera(ui::outfit_studio::CameraView::Side));
        }
    }
}

/// The picture of the outfit `n`: a made-up figure in its colour.
fn demo_outfit_picture(n: usize) -> image::RgbaImage {
    let (light, dark) = [([232, 190, 178], [120, 38, 62]), ([178, 206, 226], [34, 62, 110])][n % 2];
    image::RgbaImage::from_fn(256, 256, |x, y| {
        let (dx, dy) = ((x as f32 - 128.0).abs(), y as f32);
        let head = dx.hypot(dy - 44.0) < 22.0;
        let dress = (72.0..190.0).contains(&dy) && dx < 16.0 + (dy - 72.0) * 0.4;
        let legs = (190.0..240.0).contains(&dy) && (6.0..18.0).contains(&dx);
        let [r, g, b] = if head || dress || legs {
            dark
        } else {
            light.map(|c: u8| c.saturating_sub((y / 4) as u8))
        };
        image::Rgba([r, g, b, 255])
    })
}

#[cfg(test)]
mod tests {
    use super::covering_window;
    use egui::{Rect, pos2};

    /// The viewer's window of the human's maximised Studio, in points.
    fn screen() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1915.0, 1000.0))
    }

    #[test]
    fn the_views_step_aside_only_from_a_window_inside_over_the_avatar() {
        let over = Rect::from_min_size(pos2(500.0, 100.0), egui::vec2(1170.0, 700.0));
        assert_eq!(covering_window(false, screen(), Some(over)), Some(over), "inside, over the middle");
        // sent outside the viewer's window: egui still holds its rect inside
        assert_eq!(covering_window(true, screen(), Some(over)), None, "outside aims straight");
        assert_eq!(covering_window(false, screen(), None), None, "never drawn");
        let left = Rect::from_min_size(pos2(20.0, 100.0), egui::vec2(600.0, 700.0));
        assert_eq!(covering_window(false, screen(), Some(left)), None, "off to a side");
        let folded = Rect::from_min_size(pos2(500.0, 20.0), egui::vec2(1170.0, 30.0));
        assert_eq!(
            covering_window(false, screen(), Some(folded)),
            None,
            "its title bar at the top only"
        );
        let wide = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1915.0, 1000.0));
        assert_eq!(
            covering_window(false, screen(), Some(wide)),
            Some(wide),
            "beside_editor finds no room itself"
        );
    }
}
