//! Drawing an alpha layer on our own avatar (Outfit Studio, Aurora's own;
//! `crate::alpha_paint`). While it is on, the Studio's window is set aside
//! for the panel (`ui::outfit_studio::paint`), a press of the left button
//! on the avatar paints instead of touching, and Alt, the wheel and the
//! camera's keys keep working as ever.
//!
//! What lies under the pointer comes from the renderer's own pick of the
//! drawn faces: the texture on the face says that it is our body and which
//! part, its surface coordinates say where, whatever the pose, the shape
//! and the body worn.
//!
//! Saving asks the grid for one texture for each part of the body painted,
//! at the price shown on the button, then for the alpha layer that holds
//! them, as the wearable editor makes one. A texture already paid is used
//! again when a later step fails.

use super::*;
use crate::alpha_paint::aside::{self, Clothes};
use crate::alpha_paint::canvas::{Brush, Canvas, SIZE};
use crate::alpha_paint::save;
use crate::alpha_paint::show::{Gone, Look, Show};
use crate::alpha_paint::surface::{Region, Surface};
use crate::ui::outfit_studio::{CameraView, DrawFor, PaintAction, PaintPanel};
use crate::world::appearance::{Action, WearRequest};
use crate::world::inventory::actions;
use crate::world::outfit_studio::drawn_alphas::{self, DrawnAlpha};
use aurora_net::inventory::upload::{self, Kind, Receipt};
use aurora_render::DrawnMode;
use std::collections::{HashMap, HashSet, VecDeque};
use uuid::Uuid;

/// Points of a stroke waiting for their answer: a slow GPU skips some, the
/// brush joins the ones it gets.
const PENDING: usize = 3;
/// The server is given this long to make the layer.
const LAYER_WAIT: Duration = Duration::from_secs(60);
/// The description of an item without one, as the inventory shows it.
const NO_DESCRIPTION: &str = "(No Description)";

#[derive(Default)]
pub(super) struct AlphaPaint {
    painting: Option<Painting>,
    /// Drawings that ended, until the avatar no longer shows them.
    gone: Vec<Gone>,
    /// Points asked whose answer nobody waits for any more.
    forget: Vec<u64>,
    /// The demo's strokes (`demo_alpha_paint`).
    demo: Option<DemoStrokes>,
    /// The pictures being written on the computer: whether all were.
    pictures: Option<crossbeam_channel::Receiver<bool>>,
    /// The drawing a lost connection ended, for the next one of its card.
    kept: Option<Kept>,
}

/// A drawing that ended without the user's word.
struct Kept {
    agent: Uuid,
    /// Its card's pieces; none: an alpha of its own.
    pieces: Vec<Uuid>,
    name: String,
    canvas: Canvas,
    paid: HashMap<(Region, u64), Uuid>,
}

/// The demo's strokes, one after the other.
#[derive(Default)]
struct DemoStrokes {
    /// The skin shows since then, and the last frame.
    ready: Option<(Instant, Instant)>,
    /// How far along: 1.0 for each stroke done.
    along: f32,
    begun: u32,
}

impl AlphaPaint {
    /// The camera a drawing gives back: it goes along on a teleport and
    /// over a region's border, as the others kept do.
    pub(super) fn kept_camera(&mut self) -> Option<&mut Camera> {
        self.painting.as_mut().map(|painting| &mut painting.camera)
    }
}

/// A point asked of the renderer, and the stroke it belongs to; none: only
/// the ring follows it.
struct Asked {
    ticket: u64,
    stroke: Option<u32>,
}

struct Painting {
    /// Whose avatar it is drawn on.
    agent: Uuid,
    card: Option<DrawFor>,
    name: String,
    wear: bool,
    canvas: Canvas,
    surface: Surface,
    brush: Brush,
    look: Look,
    clothes: Clothes,
    /// The card is a skirt layer's.
    skirt: bool,
    show: Show,
    /// The strokes begun, the last one's number.
    stroke: u32,
    /// The button is down.
    down: bool,
    /// A press this frame has not looked at yet: a short click paints too.
    pressed: Option<(f32, f32)>,
    asked: VecDeque<Asked>,
    at: (f32, f32),
    /// The brush's reach on the screen (window pixels), over our skin.
    ring: Option<f32>,
    /// The last press met no skin an alpha can hide.
    missed: bool,
    /// The camera before, and the view chosen last.
    camera: Camera,
    group: usize,
    turn: f32,
    turned: bool,
    /// The parts painted, and those not paid yet; none: to count again.
    counted: Option<(usize, usize)>,
    paid: HashMap<(Region, u64), Uuid>,
    /// The price of one texture the server asked instead of the one known.
    price: Option<i32>,
    saving: Option<Saving>,
    error: String,
    leaving: bool,
}

/// A save under way.
struct Saving {
    name: String,
    /// The parts still to send, each with its mask's hash.
    todo: VecDeque<(Region, u64)>,
    total: usize,
    textures: Vec<(Region, Uuid)>,
    /// The price of one texture, as the button showed it.
    price: i32,
    step: Step,
}

enum Step {
    Encoding(Region, u64, crossbeam_channel::Receiver<Result<Vec<u8>, String>>),
    Sent(Region, u64, Uuid),
    Layer {
        parent: Uuid,
        before: HashSet<Uuid>,
        since: Instant,
    },
}

/// Whether two drawings are for one card, by its pieces (its versions can
/// have changed meanwhile), or both for none.
fn same_card(a: &[Uuid], b: &[Uuid]) -> bool {
    (a.is_empty() && b.is_empty()) || a.iter().any(|id| b.contains(id))
}

/// What a mask holds, to know a texture already paid again.
fn hash(mask: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    mask.hash(&mut hasher);
    hasher.finish()
}

/// The part's name in the inventory.
fn part_name(region: Region) -> &'static str {
    match region {
        Region::Head => "head",
        Region::Upper => "upper",
        Region::Lower => "lower",
    }
}

/// The alpha layers of that name in `parent`.
fn layers(inv: &crate::world::inventory::Inventory, parent: Uuid, name: &str) -> HashSet<Uuid> {
    inv.items
        .values()
        .filter(|it| {
            it.parent == parent
                && it.asset_type == crate::world::outfit_studio::AT_CLOTHING
                && it.flags & 0xff == u32::from(save::KIND)
                && it.name.trim() == name
        })
        .map(|it| it.id)
        .collect()
}

impl Painting {
    /// The answers that came, in the order they were asked.
    fn answers(&mut self, scene: &crate::scene::Scene, renderer: &mut Renderer, eye: (glam::Vec3, glam::Vec3), pixels: f32) {
        while let Some(asked) = self.asked.front() {
            let Some(drawn) = renderer.take_drawn(asked.ticket) else {
                return;
            };
            let stroke = asked.stroke;
            self.asked.pop_front();
            let on_skin = |face: Option<aurora_render::DrawnFace>| {
                let face = face?;
                let region = self.show.region_of(scene.record_texture(face.record)?)?;
                Some((region, face))
            };
            // a cut-out spot of our own skin is painted again, not what
            // shows through it; anything else in front keeps the brush off
            let hit = on_skin(drawn.blend).or_else(|| on_skin(drawn.opaque));
            let spot = hit.and_then(|(region, face)| {
                self.ring = Some(self.brush.radius * pixels / (face.point - eye.0).dot(eye.1).max(0.05));
                self.surface.at(region, face.st - face.st.floor())
            });
            if hit.is_none() {
                self.ring = None;
            }
            // the ring's own, or a stroke's that a later one ended
            if stroke != Some(self.stroke) {
                continue;
            }
            self.missed = spot.is_none();
            if let Some((point, normal)) = spot {
                let changed = self.canvas.paint(&self.surface, point, normal);
                self.show.changed(&changed);
            }
        }
    }

    /// The point under the pointer is asked for: of a stroke while the
    /// button is down, else for the ring.
    fn ask(&mut self, renderer: &mut Renderer, cursor: (f32, f32), over_ui: bool) {
        let mut points: Vec<((f32, f32), Option<u32>)> = Vec::new();
        if let Some(at) = self.pressed.take() {
            points.push((at, Some(self.stroke)));
            self.at = at;
        }
        if over_ui {
            self.ring = None;
        } else if self.down {
            if cursor != self.at && self.asked.len() < PENDING {
                self.at = cursor;
                points.push((cursor, Some(self.stroke)));
            }
        } else if self.asked.is_empty() && points.is_empty() {
            points.push((cursor, None));
        }
        for ((x, y), stroke) in points {
            let ticket = renderer.request_drawn(x, y, DrawnMode::Interaction);
            self.asked.push_back(Asked { ticket, stroke });
        }
        // the button is up and its last points are painted: one step to undo
        if !self.down && self.canvas.stroking() && !self.asked.iter().any(|asked| asked.stroke.is_some()) {
            self.canvas.end();
            self.counted = None;
        }
    }

    fn count(&mut self) -> (usize, usize) {
        if let Some(counted) = self.counted {
            return counted;
        }
        let painted = self.hashes();
        let to_pay = painted.iter().filter(|part| !self.paid.contains_key(part)).count();
        *self.counted.insert((painted.len(), to_pay))
    }

    /// The parts painted, each with its mask's hash.
    fn hashes(&self) -> Vec<(Region, u64)> {
        save::painted(&self.canvas)
            .into_iter()
            .filter_map(|region| Some((region, hash(self.canvas.mask(region)?))))
            .collect()
    }

    fn redraw(&mut self, changed: &[(Region, crate::alpha_paint::canvas::Rect)]) {
        self.show.changed(changed);
        self.counted = None;
    }
}

impl App {
    /// An alpha is being drawn.
    pub(super) fn alpha_painting(&self) -> bool {
        self.alpha_paint.painting.is_some()
    }

    /// Starts a drawing, for a card or by itself. The camera frames the part
    /// of the body the card's place dresses.
    pub(super) fn alpha_paint_start(&mut self, card: Option<DrawFor>, group: usize) {
        if self.alpha_painting() {
            return;
        }
        if self.wearable_ui.open || self.shape_ui.open {
            self.outfit_studio_ui.message = aurora_i18n::tr!("outfit-studio-paint-editor-open").to_owned();
            self.outfit_studio_ui.warn = true;
            return;
        }
        let name = match &card {
            Some(card) => aurora_i18n::tr!("outfit-studio-paint-name-for", name = card.name.clone()),
            None => aurora_i18n::tr!("outfit-studio-paint-name-alone").to_owned(),
        };
        // with an alpha of the card on, the drawing starts from the whole
        // body and takes its place; else it goes on beside what is worn
        let whole = card.as_ref().is_some_and(|card| !card.alphas_worn.is_empty());
        let skirt = card.iter().flat_map(|card| &card.items).any(|id| {
            let it = self.world.inventory.items.get(id);
            it.is_some_and(|it| {
                it.asset_type == crate::world::outfit_studio::AT_CLOTHING
                    && it.flags & 0xff == u32::from(crate::world::outfit_studio::wt::SKIRT)
            })
        });
        let agent = self.world.agent_id;
        let pieces = card.as_ref().map(|card| card.pieces.clone()).unwrap_or_default();
        let kept = self
            .alpha_paint
            .kept
            .take_if(|kept| kept.agent == agent && same_card(&kept.pieces, &pieces));
        let back = kept.is_some();
        let (name, canvas, paid) = match kept {
            Some(kept) => (kept.name, kept.canvas, kept.paid),
            None => (save::clean_name(&name), Canvas::default(), HashMap::new()),
        };
        self.alpha_paint.painting = Some(Painting {
            agent,
            name,
            card,
            wear: true,
            canvas,
            surface: Surface::new(&self.world.avatar_lib.parts),
            brush: Brush::default(),
            look: Look { red: false, whole },
            clothes: Clothes::default(),
            skirt,
            show: Show::default(),
            stroke: 0,
            down: false,
            pressed: None,
            asked: VecDeque::new(),
            at: self.cursor_pos,
            ring: None,
            missed: false,
            camera: self.camera.clone(),
            group,
            turn: 0.0,
            turned: self.avatar_turned(),
            counted: None,
            paid,
            price: None,
            saving: None,
            error: if back {
                aurora_i18n::tr!("outfit-studio-paint-back").to_owned()
            } else {
                String::new()
            },
            leaving: false,
        });
        self.studio_camera(group, 0.0, false);
        log::info!("alpha drawing: started");
    }

    /// Ends the drawing: the avatar, its clothes and the camera as before.
    pub(super) fn alpha_paint_end(&mut self) {
        let Some(painting) = self.alpha_paint.painting.take() else {
            return;
        };
        self.alpha_paint.forget.extend(painting.asked.iter().map(|asked| asked.ticket));
        self.alpha_paint.gone.push(painting.show.close(&mut self.world));
        self.world.set_worn_aside(HashSet::new());
        self.camera = painting.camera;
    }

    /// The session ended under the drawing: what is painted is kept for the
    /// next drawing of the same card (`alpha_paint_start`), its parts paid
    /// for with it.
    pub(super) fn alpha_paint_session_ended(&mut self) {
        if let Some(painting) = &mut self.alpha_paint.painting {
            painting.canvas.end();
            if !save::painted(&painting.canvas).is_empty() {
                self.alpha_paint.kept = Some(Kept {
                    agent: painting.agent,
                    pieces: painting.card.as_ref().map(|card| card.pieces.clone()).unwrap_or_default(),
                    name: painting.name.clone(),
                    canvas: std::mem::take(&mut painting.canvas),
                    paid: std::mem::take(&mut painting.paid),
                });
            }
        }
        self.alpha_paint_end();
    }

    /// Before Aurora quits or logs out: true when no drawing would be lost.
    /// Else the panel asks what to do with it, or goes on saving it; the
    /// interface comes back for it where it was off.
    pub(super) fn alpha_paint_may_leave(&mut self) -> bool {
        let Some(painting) = &mut self.alpha_paint.painting else {
            return true;
        };
        painting.canvas.end();
        painting.counted = None;
        if painting.saving.is_none() {
            if painting.count().0 == 0 {
                self.alpha_paint_end();
                return true;
            }
            painting.leaving = true;
        }
        if self.interface.ui_off {
            let ctx = self.egui_ctx.clone();
            self.interface.set_ui_off(&ctx, false);
        }
        false
    }

    /// Whether another editor of the avatar has to wait: it would show its
    /// own skin instead of the one drawn on. The panel says so.
    pub(super) fn alpha_paint_keeps_skin(&mut self) -> bool {
        let Some(painting) = &mut self.alpha_paint.painting else {
            return false;
        };
        painting.error = aurora_i18n::tr!("outfit-studio-paint-finish-first").to_owned();
        true
    }

    /// A press of the left button on the world: a stroke begins. True when
    /// it took the press; Alt keeps moving the camera.
    pub(super) fn alpha_paint_press(&mut self) -> bool {
        if self.alt {
            return false;
        }
        let cursor = self.cursor_pos;
        let Some(painting) = &mut self.alpha_paint.painting else {
            return false;
        };
        if painting.saving.is_none() && !painting.leaving && painting.show.ready() {
            painting.error.clear();
            painting.stroke = painting.stroke.wrapping_add(1);
            painting.canvas.begin(painting.brush);
            painting.down = true;
            painting.pressed = Some(cursor);
        }
        true
    }

    pub(super) fn alpha_paint_release(&mut self) {
        if let Some(painting) = &mut self.alpha_paint.painting {
            painting.down = false;
        }
    }

    /// Whether the drawing takes this press, asked before the world's
    /// bindings see it.
    pub(super) fn alpha_paint_takes_key(&self, code: winit::keyboard::KeyCode, mods: crate::keybinds::Mods) -> bool {
        self.alpha_painting() && !self.web_has_focus() && ui::outfit_studio::paint_takes_key(&self.egui_ctx, code, mods)
    }

    /// Every frame, before it is laid out: the strokes, and what of the
    /// avatar shows.
    pub(super) fn alpha_paint_frame(&mut self, renderer: &mut Renderer) {
        for ticket in self.alpha_paint.forget.drain(..) {
            renderer.forget_drawn(ticket);
        }
        self.alpha_paint.gone.retain_mut(|gone| !gone.free(&mut self.scene, renderer));
        // (here and not with the panel: a save goes on with the interface off)
        self.alpha_paint_step();
        if !self.alpha_painting() {
            return;
        }
        let turned = self.avatar_turned();
        let demo = self.demo_alpha_strokes(renderer.size());
        let over_ui = demo.is_none() && self.interface_under_cursor();
        let cursor = demo.unwrap_or(self.cursor_pos);
        let forward = (self.camera.target - self.camera.position).normalize_or_zero();
        let eye = (self.camera.position, forward);
        let pixels = renderer.size().1 as f32 * 0.5 / (self.camera.fov_y * 0.5).tan().max(0.01);
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        painting.answers(&self.scene, renderer, eye, pixels);
        painting.ask(renderer, cursor, over_ui);
        painting.show.set_look(painting.look);
        // (a skirt is a part of the system body, no object to set aside)
        painting.show.set_skirt(match painting.clothes {
            Clothes::All => true,
            Clothes::Piece => painting.skirt,
            Clothes::None => false,
        });
        painting.show.frame(&mut self.world, &mut self.scene, renderer, &painting.canvas);
        let piece = painting.card.as_ref().map_or(&[][..], |card| &card.items);
        let hidden = aside::aside(&self.world, painting.clothes, piece);
        self.world.set_worn_aside(hidden);
        // the pose turned the avatar around: seen from the same side again
        if painting.turned != turned {
            painting.turned = turned;
            let (group, turn) = (painting.group, painting.turn);
            self.studio_camera(group, turn, false);
        }
    }

    /// `AURORA_DEMO_OUTFIT_STUDIO=alpha`: an alpha drawn for the leather
    /// jacket of the demo's outfit.
    pub(super) fn demo_alpha_paint(&mut self) {
        let name = aurora_i18n::tr!("world-appearance-leather-jacket-2");
        let Some(piece) = self.world.inventory.items.values().find(|it| it.name == name).map(|it| it.id) else {
            return;
        };
        self.alpha_paint.demo = Some(DemoStrokes::default());
        let card = DrawFor {
            name: name.to_owned(),
            piece,
            place: crate::world::outfit_studio::board::Place::Top,
            pieces: vec![piece],
            items: vec![piece],
            alphas_worn: Vec::new(),
        };
        self.alpha_paint_start(Some(card), 7);
    }

    /// Where the demo's brush is this frame, once the skin is there and the
    /// camera has arrived: one stroke down the middle of the view, one across
    /// it. Each lasts as long at any frame rate, with points enough at a low
    /// one.
    fn demo_alpha_strokes(&mut self, (w, h): (u32, u32)) -> Option<(f32, f32)> {
        const ARRIVAL: Duration = Duration::from_secs(3);
        const STROKE: f32 = 1.0;
        const POINTS: f32 = 24.0;
        let demo = self.alpha_paint.demo.as_mut()?;
        let painting = self.alpha_paint.painting.as_mut()?;
        if !painting.show.ready() {
            return None;
        }
        let now = Instant::now();
        let (since, last) = *demo.ready.get_or_insert((now, now));
        demo.ready = Some((since, now));
        if now.duration_since(since) < ARRIVAL {
            return None;
        }
        demo.along += (now.duration_since(last).as_secs_f32() / STROKE).min(1.0 / POINTS);
        if demo.along >= 2.0 {
            painting.down = false;
            self.alpha_paint.demo = None;
            return None;
        }
        // it rests at the end of a stroke, for its last points to be painted
        let along = (demo.along.fract() * 1.25).min(1.0);
        let (x, y) = if demo.along < 1.0 {
            (0.5, 0.40 + 0.2 * along)
        } else {
            (0.44 + 0.12 * along, 0.45)
        };
        let at = (x * w as f32, y * h as f32);
        if demo.along >= demo.begun as f32 {
            demo.begun += 1;
            painting.stroke = painting.stroke.wrapping_add(1);
            painting.canvas.begin(painting.brush);
            painting.pressed = Some(at);
            painting.down = true;
        }
        Some(at)
    }

    pub(super) fn alpha_paint_gpu_reset(&mut self) {
        if let Some(painting) = &mut self.alpha_paint.painting {
            painting.show.gpu_reset();
            painting.asked.clear();
        }
        for gone in &mut self.alpha_paint.gone {
            gone.gpu_reset();
        }
    }

    /// A copy of the skin whose write video memory lost
    /// (app/lost_textures.rs): true when it is the drawing's.
    pub(super) fn alpha_paint_texture_lost(&mut self, slot: u32) -> bool {
        self.alpha_paint.painting.as_mut().is_some_and(|painting| painting.show.lost(slot))
    }

    /// The panel and the brush's ring, in the Studio's stead.
    pub(super) fn alpha_paint_panel(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        let keys = !self.web_has_focus();
        let price = self.photo_prices().cost(Kind::Texture, (SIZE as u32, SIZE as u32));
        let balance = self.world.balance;
        let ppp = ctx.pixels_per_point();
        let pointer = self.cursor_points();
        let over_ui = self.interface_under_cursor();
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        let price = painting.price.or(price);
        let (painted, to_pay) = painting.count();
        let saving = painting.saving.as_ref().map(|saving| match &saving.step {
            Step::Layer { .. } => aurora_i18n::tr!("outfit-studio-paint-saving-layer").to_owned(),
            _ => aurora_i18n::tr!(
                "outfit-studio-paint-saving",
                part = saving.total - saving.todo.len(),
                count = saving.total
            ),
        });
        let mut panel = PaintPanel {
            card: painting.card.as_ref().map(|card| card.name.as_str()),
            brush: &mut painting.brush,
            look: &mut painting.look,
            clothes: &mut painting.clothes,
            name: &mut painting.name,
            wear: &mut painting.wear,
            part: painting.group,
            painted,
            to_pay,
            price,
            balance,
            can_undo: painting.canvas.can_undo(),
            can_redo: painting.canvas.can_redo(),
            ready: painting.show.ready(),
            waiting: painting.show.waiting(),
            missed: painting.missed,
            saving: saving.as_deref(),
            error: &painting.error,
            leaving: painting.leaving,
            keys,
        };
        let action = ui::outfit_studio::paint_panel(ctx, p, &mut panel);
        if let Some(ring) = painting.ring.filter(|_| !over_ui && !self.alt && painting.saving.is_none()) {
            ui::outfit_studio::paint_ring(ctx, p, pointer, ring / ppp, &painting.brush, painting.down);
        }
        if let Some(action) = action {
            self.alpha_paint_action(action, price);
        }
    }

    fn alpha_paint_action(&mut self, action: PaintAction, price: Option<i32>) {
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        match action {
            PaintAction::Undo => {
                let changed = painting.canvas.undo();
                painting.redraw(&changed);
            }
            PaintAction::Redo => {
                let changed = painting.canvas.redo();
                painting.redraw(&changed);
            }
            PaintAction::Clear => {
                let changed = painting.canvas.clear();
                painting.redraw(&changed);
            }
            PaintAction::Camera(view) => {
                painting.turn = view_turn(view);
                let (group, turn) = (painting.group, painting.turn);
                self.studio_camera(group, turn, false);
            }
            PaintAction::Part(group) => {
                painting.group = group;
                let turn = painting.turn;
                self.studio_camera(group, turn, false);
            }
            PaintAction::Save => {
                if let Some(price) = price {
                    self.alpha_paint_save(price);
                }
            }
            PaintAction::Picture => {
                painting.error.clear();
                self.alpha_paint.pictures = Some(pictures(painting));
            }
            PaintAction::Cancel => {
                // a stroke still held counts too
                painting.canvas.end();
                painting.down = false;
                painting.counted = None;
                if painting.count().0 == 0 {
                    self.alpha_paint_end();
                } else {
                    painting.leaving = true;
                }
            }
            PaintAction::Discard => self.alpha_paint_end(),
            PaintAction::Stay => painting.leaving = false,
        }
    }

    /// Save was pressed, with `price` for one texture on the button.
    fn alpha_paint_save(&mut self, price: i32) {
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        let name = save::clean_name(&painting.name);
        if painting.saving.is_some() || name.is_empty() {
            return;
        }
        painting.canvas.end();
        painting.error.clear();
        let (paid, todo): (Vec<_>, Vec<_>) = painting.hashes().into_iter().partition(|part| painting.paid.contains_key(part));
        let textures = paid.iter().filter_map(|part| Some((part.0, *painting.paid.get(part)?))).collect();
        log::info!(
            "alpha drawing: save of {} texture(s) at L$ {price} each, {} already paid",
            todo.len(),
            paid.len()
        );
        painting.saving = Some(Saving {
            name,
            total: todo.len(),
            todo: todo.into(),
            textures,
            price,
            // replaced at once by `alpha_paint_next`
            step: Step::Sent(Region::Head, 0, Uuid::nil()),
        });
        self.alpha_paint_next();
    }

    /// The next part is encoded, or the layer made of them all.
    fn alpha_paint_next(&mut self) {
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        let Some(saving) = &mut painting.saving else {
            return;
        };
        let Some((region, hash)) = saving.todo.pop_front() else {
            self.alpha_paint_layer();
            return;
        };
        let Some(mask) = painting.canvas.mask(region).cloned() else {
            return;
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.scene.jobs.execute(move || {
            let _ = tx.send(save::texture(&mask));
        });
        saving.step = Step::Encoding(region, hash, rx);
    }

    /// The layer's asset, sent as one new item: beside the card's piece
    /// where that folder takes items, else in the clothing folder.
    fn alpha_paint_layer(&mut self) {
        let rights = self.settings.inventory.creation_permissions.wearables.permissions();
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        let Some(saving) = &mut painting.saving else {
            return;
        };
        let inv = &self.world.inventory;
        let beside = painting
            .card
            .as_ref()
            // (not into the folder of a version of the user's own: the
            // alpha is for the whole card and would go with it)
            .and_then(|card| card.pieces.iter().find(|id| **id == card.piece).or(card.pieces.first()))
            .and_then(|piece| inv.items.get(piece))
            .map(|it| it.parent)
            .filter(|folder| actions::destination(inv, *folder));
        let parent = beside
            .or_else(|| actions::system(inv, crate::world::outfit_studio::AT_CLOTHING))
            .unwrap_or(inv.root);
        match save::layer(&saving.name, self.world.agent_id, rights, &saving.textures) {
            Ok(data) => {
                saving.step = Step::Layer {
                    parent,
                    before: layers(inv, parent, &saving.name),
                    since: Instant::now(),
                };
                let name = saving.name.clone();
                self.send(NetCommand::CreateInventoryWearable {
                    parent,
                    kind: save::KIND,
                    name,
                    data,
                    permissions: None,
                });
            }
            Err(error) => self.alpha_paint_failed(error),
        }
    }

    /// The save's own turn, each frame: an encoded part is sent, the layer
    /// that came is worn.
    fn alpha_paint_step(&mut self) {
        let written = self.alpha_paint.pictures.as_ref().map(|rx| rx.try_recv());
        match written {
            None | Some(Err(crossbeam_channel::TryRecvError::Empty)) => {}
            Some(answer) => {
                self.alpha_paint.pictures = None;
                if answer == Ok(false)
                    && let Some(painting) = &mut self.alpha_paint.painting
                {
                    painting.error = aurora_i18n::tr!("outfit-studio-paint-picture-failed").to_owned();
                }
            }
        }
        let Some(painting) = &self.alpha_paint.painting else {
            return;
        };
        let Some(saving) = &painting.saving else {
            return;
        };
        match &saving.step {
            Step::Encoding(region, hash, rx) => {
                let (region, hash) = (*region, *hash);
                match rx.try_recv() {
                    Ok(Ok(data)) => self.alpha_paint_send(region, hash, data),
                    Ok(Err(error)) => self.alpha_paint_failed(error),
                    Err(crossbeam_channel::TryRecvError::Empty) => {}
                    Err(crossbeam_channel::TryRecvError::Disconnected) => self.alpha_paint_failed("encoding".to_owned()),
                }
            }
            Step::Sent(..) => {}
            Step::Layer { parent, before, since } => {
                let made = layers(&self.world.inventory, *parent, &saving.name)
                    .into_iter()
                    .find(|id| !before.contains(id));
                let late = since.elapsed() >= LAYER_WAIT;
                if let Some(item) = made {
                    self.alpha_paint_saved(item);
                } else if late {
                    self.alpha_paint_failed(aurora_i18n::tr!("outfit-studio-paint-no-layer").to_owned());
                }
            }
        }
    }

    fn alpha_paint_send(&mut self, region: Region, hash: u64, data: Vec<u8>) {
        let permissions = self.settings.imports.permissions();
        let inv = &self.world.inventory;
        let folder = actions::system(inv, 0).unwrap_or(inv.root);
        let Some(saving) = self.alpha_paint.painting.as_mut().and_then(|painting| painting.saving.as_mut()) else {
            return;
        };
        let request = Uuid::new_v4();
        let upload = upload::Request {
            kind: Kind::Texture,
            folder,
            name: save::clean_name(&format!("{} {}", part_name(region), saving.name)),
            description: NO_DESCRIPTION.to_owned(),
            permissions,
            expected_cost: saving.price,
            data,
        };
        log::info!("alpha drawing: {} part sent, {} bytes", part_name(region), upload.data.len());
        saving.step = Step::Sent(region, hash, request);
        self.send(NetCommand::UploadAsset { request, upload });
    }

    /// An item the server made: the layer of the save (true), which the
    /// inventory's windows then leave alone.
    pub(super) fn alpha_paint_created(&mut self, item: &aurora_net::inventory::InvItem) -> bool {
        let saving = self.alpha_paint.painting.as_ref().and_then(|painting| painting.saving.as_ref());
        let ours = saving.is_some_and(|saving| match &saving.step {
            Step::Layer { parent, .. } => {
                item.parent == *parent
                    && item.asset_type == crate::world::outfit_studio::AT_CLOTHING
                    && item.flags & 0xff == u32::from(save::KIND)
                    && item.name.trim() == saving.name
            }
            _ => false,
        });
        if ours {
            self.world.inventory.add_items(vec![item.clone()]);
            self.alpha_paint_saved(item.id);
        }
        ours
    }

    /// The upload this request belongs to is the drawing's.
    pub(super) fn alpha_paint_owns(&self, request: Uuid) -> bool {
        let saving = self.alpha_paint.painting.as_ref().and_then(|painting| painting.saving.as_ref());
        saving.is_some_and(|saving| matches!(saving.step, Step::Sent(_, _, sent) if sent == request))
    }

    /// The server's answer to a part's upload.
    pub(super) fn alpha_paint_uploaded(&mut self, result: Result<Receipt, upload::Error>) {
        let Some(painting) = &mut self.alpha_paint.painting else {
            return;
        };
        let Some(saving) = &mut painting.saving else {
            return;
        };
        let Step::Sent(region, hash, _) = saving.step else {
            return;
        };
        match result {
            Ok(receipt) => {
                log::info!("alpha drawing: {} part saved for L$ {}", part_name(region), receipt.cost);
                painting.paid.insert((region, hash), receipt.item.asset_id);
                painting.counted = None;
                saving.textures.push((region, receipt.item.asset_id));
                self.world.inventory.add_items(vec![receipt.item]);
                self.alpha_paint_next();
            }
            // paid and there, only the inventory does not show it yet
            Err(upload::Error::Verification(Some(asset))) => {
                log::warn!("alpha drawing: {} part saved, its item not read back", part_name(region));
                painting.paid.insert((region, hash), asset);
                painting.counted = None;
                saving.textures.push((region, asset));
                self.alpha_paint_next();
            }
            Err(error) => {
                let text = match error {
                    upload::Error::PriceChanged(Some(cost)) => {
                        painting.price = Some(cost);
                        aurora_i18n::tr!("outfit-studio-paint-price-changed", cost = cost).to_owned()
                    }
                    upload::Error::Unknown | upload::Error::Uncertain(_) | upload::Error::Verification(None) => {
                        aurora_i18n::tr!("outfit-studio-paint-unknown").to_owned()
                    }
                    other => crate::imports::ui::error(other),
                };
                self.alpha_paint_failed(text);
            }
        }
    }

    /// The save stops, the drawing stays to be saved again.
    fn alpha_paint_failed(&mut self, error: String) {
        log::warn!("alpha drawing: not saved: {error}");
        if let Some(painting) = &mut self.alpha_paint.painting {
            painting.saving = None;
            painting.counted = None;
            painting.error = aurora_i18n::tr!("outfit-studio-paint-failed", error = error);
        }
    }

    /// The layer is there: linked to its card, worn, the drawing over.
    fn alpha_paint_saved(&mut self, item: Uuid) {
        let Some(painting) = &self.alpha_paint.painting else {
            return;
        };
        log::info!("alpha drawing: layer made");
        let name = painting.saving.as_ref().map(|saving| saving.name.clone()).unwrap_or_default();
        let wear = painting.wear;
        let card = painting.card.clone();
        let whole = painting.look.whole;
        self.alpha_paint_end();
        let mut remove = Vec::new();
        if let Some(card) = card {
            let body = self.studio_body();
            let drawn = DrawnAlpha {
                item,
                pieces: card.pieces,
                body: drawn_alphas::body_name(&body),
                ..Default::default()
            };
            // the parts the card's own alphas hide were left to them, unless
            // the whole body showed
            let kept = if whole {
                remove = card.alphas_worn;
                Vec::new()
            } else {
                card.alphas_worn
            };
            self.world.outfit_studio.edit(|d| d.link_alpha(drawn, &kept));
        }
        if wear {
            self.wear_from_studio(Action::Force {
                remove,
                wear: vec![WearRequest {
                    item,
                    replace: false,
                    point: 0,
                }],
            });
        }
        self.outfit_studio_ui.message = aurora_i18n::tr!("outfit-studio-paint-saved", name = name);
        self.outfit_studio_ui.warn = false;
    }
}

/// How far around the avatar a view stands from its front.
pub(super) fn view_turn(view: CameraView) -> f32 {
    match view {
        CameraView::Front => 0.0,
        CameraView::Side => std::f32::consts::FRAC_PI_2,
        CameraView::Back => std::f32::consts::PI,
    }
}

/// The painted parts as PNG files in a folder the user chooses, white where
/// the skin shows and clear where it is hidden, as Second Life takes them.
/// Answers whether all were written; not at all when no folder was chosen.
fn pictures(painting: &Painting) -> crossbeam_channel::Receiver<bool> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    let name = save::clean_name(&painting.name);
    let parts: Vec<(String, Vec<u8>)> = save::painted(&painting.canvas)
        .into_iter()
        .filter_map(|region| {
            Some((
                format!("{} {}", file_stem(&name), part_name(region)),
                save::pixels(painting.canvas.mask(region)?),
            ))
        })
        .collect();
    std::thread::spawn(move || {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let mut all = true;
        for (stem, pixels) in parts {
            // a file already there is never written over
            let path = (1..)
                .map(|n| folder.join(if n == 1 { format!("{stem}.png") } else { format!("{stem} {n}.png") }))
                .find(|path| !path.exists());
            let (Some(path), Some(image)) = (path, image::RgbaImage::from_raw(SIZE as u32, SIZE as u32, pixels)) else {
                all = false;
                continue;
            };
            match image.save(&path) {
                Ok(()) => log::info!("alpha drawing: picture saved"),
                Err(error) => {
                    all = false;
                    log::warn!("alpha drawing: picture not saved: {error}");
                }
            }
        }
        let _ = tx.send(all);
    });
    rx
}

/// A name without what Windows keeps out of a file's.
fn file_stem(name: &str) -> String {
    let plain: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    let plain = plain.trim().trim_end_matches('.').to_owned();
    if plain.is_empty() { "alpha".to_owned() } else { plain }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_windows_takes() {
        assert_eq!(file_stem("Tilda: Dress / red - alpha."), "Tilda  Dress   red - alpha");
        assert_eq!(file_stem("???"), "alpha");
    }

    #[test]
    fn a_kept_drawing_comes_back_for_its_own_card_only() {
        let [one, two, three] = [1, 2, 3].map(Uuid::from_u128);
        assert!(same_card(&[], &[]));
        assert!(same_card(&[one, two], &[two, three]));
        assert!(!same_card(&[one], &[two]));
        assert!(!same_card(&[one], &[]) && !same_card(&[], &[one]));
    }

    #[test]
    fn a_mask_painted_again_the_same_way_is_the_one_paid() {
        assert_eq!(hash(&[0, 255]), hash(&[0, 255]));
        assert_ne!(hash(&[0, 255]), hash(&[255, 0]));
    }
}
