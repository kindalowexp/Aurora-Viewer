//! The masks on the avatar, live: the worn skin (each baked texture of the
//! body) copied once, the mask laid over it, and only the pixels a stroke
//! touched sent to the GPU again. The avatar shows the copy as it shows the
//! wearable editor's preview (`World::paint_bakes`), on this viewer only;
//! nothing is sent to anyone.

use super::canvas::{Canvas, Mask, Rect, SIZE};
use super::surface::Region;
use crate::scene::Scene;
use crate::scene::avatar::{self, IMG_DEFAULT_AVATAR, IMG_INVISIBLE};
use crate::scene::jobs::AlphaKind;
use crate::scene::textures::PreviewRevision;
use crate::world::World;
use aurora_render::{MipLevel, Renderer};
use rayon::prelude::*;
use std::collections::HashMap;
use uuid::Uuid;

/// The red of what is hidden, and how much of it covers the skin.
const RED: [u32; 3] = [230, 30, 60];
const RED_SHARE: u32 = 165;

/// How the body is shown while drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// What is painted is red instead of gone.
    pub red: bool,
    /// The whole body, also where the alphas worn now hide it.
    pub whole: bool,
}

type Skin = Vec<u8>;

#[derive(Default)]
struct Part {
    /// The worn baked texture held in the streamer.
    worn: Option<Uuid>,
    /// The pixels of it the skin was last made from.
    made: Option<PreviewRevision>,
    job: Option<crossbeam_channel::Receiver<Option<Skin>>>,
    skin: Option<Skin>,
    /// The texture shown instead, and its slot.
    id: Uuid,
    slot: Option<u32>,
    /// Video memory had no room for the last write of it.
    lost: bool,
    dirty: Option<Rect>,
}

#[derive(Default)]
pub struct Show {
    parts: [Part; 3],
    look: Look,
    /// The skirt layer's own part of the body is set aside.
    no_skirt: bool,
    published: HashMap<usize, Uuid>,
}

/// The baked texture of the system body's skirt (`scene::avatar`).
const SKIRT: usize = 19;

/// The skin of a part of the body, `None` when it has none of its own.
fn worn_skin(world: &World, me: usize, region: Region) -> Option<Uuid> {
    world
        .worn_bake_texture(me, region.bake())
        .filter(|id| !id.is_nil() && !matches!(*id, IMG_DEFAULT_AVATAR | IMG_INVISIBLE | aurora_prim::te::IMG_DEFAULT))
}

impl Show {
    pub fn set_look(&mut self, look: Look) {
        if self.look != look {
            self.look = look;
            for part in &mut self.parts {
                part.dirty = Some(Rect::ALL);
            }
        }
    }

    /// The skirt a skirt layer gives the system body is a part of its own
    /// over the legs: set aside with the clothes.
    pub fn set_skirt(&mut self, shown: bool) {
        self.no_skirt = !shown;
    }

    /// The part of the body a drawn face shows, by the texture on it.
    pub fn region_of(&self, texture: Uuid) -> Option<Region> {
        Region::ALL
            .into_iter()
            .find(|region| self.parts[region.index()].slot.is_some() && self.parts[region.index()].id == texture)
    }

    /// At least a part of the body can be painted.
    pub fn ready(&self) -> bool {
        self.parts.iter().any(|part| part.slot.is_some())
    }

    /// The skin of a part is still on its way.
    pub fn waiting(&self) -> bool {
        self.parts.iter().any(|part| part.worn.is_some() && part.slot.is_none())
    }

    pub fn changed(&mut self, changes: &[(Region, Rect)]) {
        for (region, rect) in changes {
            let part = &mut self.parts[region.index()];
            part.dirty = Some(part.dirty.map_or(*rect, |known| known.join(*rect)));
        }
    }

    /// Every frame: follows the worn skin and sends what changed.
    pub fn frame(&mut self, world: &mut World, scene: &mut Scene, renderer: &mut Renderer, canvas: &Canvas) {
        let Some(me) = world.objects.index_of_uuid(&world.agent_id) else {
            return;
        };
        for region in Region::ALL {
            let worn = worn_skin(world, me, region);
            let part = &mut self.parts[region.index()];
            if part.worn != worn {
                if let Some(id) = worn {
                    let name = avatar::bake_name(region.bake()).unwrap_or_default();
                    scene.textures.acquire(renderer, id, world.bake_source(world.agent_id, name, id));
                }
                if let Some(old) = std::mem::replace(&mut part.worn, worn) {
                    scene.textures.release(&old);
                }
                part.made = None;
                part.job = None;
            }
            part.follow(scene);
            let Some(skin) = &part.skin else {
                continue;
            };
            let Some(rect) = part.dirty.take() else {
                continue;
            };
            let pixels = lay(skin, canvas.mask(region), rect, self.look);
            let whole = [MipLevel {
                width: SIZE as u32,
                height: SIZE as u32,
                data: &pixels,
            }];
            match part.slot {
                // video memory lost the last write: the whole copy again
                Some(slot) if part.lost => {
                    part.lost = !(rect == Rect::ALL && renderer.replace_texture(slot, &whole));
                    if part.lost {
                        part.dirty = Some(Rect::ALL);
                    }
                }
                Some(slot) => {
                    renderer.update_texture_region(slot, rect.x as u32, rect.y as u32, rect.w as u32, rect.h as u32, &pixels);
                }
                None => {
                    part.slot = (rect == Rect::ALL).then(|| renderer.create_texture(&whole)).flatten();
                    let Some(slot) = part.slot else {
                        // no room for it now: tried again next frame
                        part.dirty = Some(Rect::ALL);
                        continue;
                    };
                    part.id = Uuid::new_v4();
                    // cut out whatever is painted later: its pass is chosen
                    // once, the pixels change with every stroke
                    scene.textures.register_local_image(part.id, slot, AlphaKind::Mask, true);
                }
            }
        }
        let mut shown: HashMap<usize, Uuid> = Region::ALL
            .into_iter()
            .filter(|region| self.parts[region.index()].slot.is_some() && self.parts[region.index()].worn.is_some())
            .map(|region| (region.bake(), self.parts[region.index()].id))
            .collect();
        if self.no_skirt && !shown.is_empty() {
            shown.insert(SKIRT, IMG_INVISIBLE);
        }
        if self.published != shown {
            self.published.clone_from(&shown);
            world.paint_bakes(shown);
        }
    }

    /// The avatar shows its own skin again. The copies are let go by
    /// `free`, once the avatar no longer draws them (`Gone`).
    pub fn close(mut self, world: &mut World) -> Gone {
        world.preview_bakes(HashMap::new());
        self.published.clear();
        Gone { show: self, frames: 3 }
    }

    /// After a GPU recovery the copies' slots are gone with the old
    /// renderer (`app::gpu_recovery`): they are made again.
    pub fn gpu_reset(&mut self) {
        for part in &mut self.parts {
            part.slot = None;
            part.lost = false;
            part.dirty = Some(Rect::ALL);
        }
    }

    /// Video memory had no room for the last write of this slot
    /// (`Renderer::take_lost_textures`): sent again whole, if it is ours.
    pub fn lost(&mut self, slot: u32) -> bool {
        let Some(part) = self.parts.iter_mut().find(|part| part.slot == Some(slot)) else {
            return false;
        };
        part.lost = true;
        part.dirty = Some(Rect::ALL);
        true
    }
}

/// A drawing that ended: its copies of the skin until no frame shows them.
pub struct Gone {
    show: Show,
    frames: u8,
}

impl Gone {
    /// Every frame, until true.
    pub fn free(&mut self, scene: &mut Scene, renderer: &mut Renderer) -> bool {
        self.frames = self.frames.saturating_sub(1);
        if self.frames > 0 {
            return false;
        }
        for part in &mut self.show.parts {
            if let Some(slot) = part.slot.take() {
                scene.textures.unregister_local(&part.id);
                renderer.free_texture(slot);
            }
            if let Some(worn) = part.worn.take() {
                scene.textures.release(&worn);
            }
        }
        true
    }

    pub fn gpu_reset(&mut self) {
        self.show.gpu_reset();
    }
}

impl Part {
    /// The worn texture's pixels as they get finer, read by a worker.
    fn follow(&mut self, scene: &mut Scene) {
        let Some(worn) = self.worn else {
            return;
        };
        scene.textures.note_usage_fixed(&worn, f32::MAX);
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(skin) => {
                    self.job = None;
                    if let Some(skin) = skin {
                        self.skin = Some(skin);
                        self.dirty = Some(Rect::ALL);
                    }
                }
                Err(crossbeam_channel::TryRecvError::Empty) => return,
                Err(crossbeam_channel::TryRecvError::Disconnected) => self.job = None,
            }
        }
        let source = scene.textures.bake_source(&worn);
        let revision = source.bake_revision();
        if !source.bake_ready(worn) || self.made == Some(revision) {
            return;
        }
        self.made = Some(revision);
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.job = Some(rx);
        scene.jobs.execute(move || {
            let _ = tx.send(source.bake_image(worn).and_then(|image| skin_of(image.size, &image.rgba)));
        });
    }
}

/// The pixels of a baked texture at the masks' size.
fn skin_of(size: [u32; 2], rgba: &[u8]) -> Option<Skin> {
    let edge = SIZE as u32;
    if size == [edge, edge] {
        return (rgba.len() == SIZE * SIZE * 4).then(|| rgba.to_vec());
    }
    let image = image::RgbaImage::from_raw(size[0], size[1], rgba.to_vec())?;
    Some(image::imageops::resize(&image, edge, edge, image::imageops::FilterType::Triangle).into_raw())
}

/// The skin under `rect` with its mask, as the avatar shows it.
fn lay(skin: &Skin, mask: Option<&Mask>, rect: Rect, look: Look) -> Vec<u8> {
    let mut out = vec![0; rect.w * rect.h * 4];
    out.par_chunks_exact_mut(rect.w * 4).zip(rect.rows_par()).for_each(|(line, row)| {
        for (pixel, i) in line.as_chunks_mut::<4>().0.iter_mut().zip(row) {
            let hidden = u32::from(mask.map_or(0, |mask| mask[i]));
            let at = i * 4;
            let shown = if look.whole { 255 } else { u32::from(skin[at + 3]) };
            for (channel, red) in RED.into_iter().enumerate() {
                let own = u32::from(skin[at + channel]);
                let share = if look.red { hidden * RED_SHARE / 255 } else { 0 };
                pixel[channel] = ((own * (255 - share) + red * share) / 255) as u8;
            }
            let kept = if look.red { shown } else { shown * (255 - hidden) / 255 };
            pixel[3] = kept as u8;
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin() -> Skin {
        [100, 80, 60, 255].repeat(SIZE * SIZE)
    }

    #[test]
    fn what_is_painted_is_gone_or_red() {
        let mut mask = vec![0; SIZE * SIZE];
        mask[1] = 255;
        let rect = Rect { x: 0, y: 0, w: 2, h: 1 };
        let gone = lay(&skin(), Some(&mask), rect, Look::default());
        assert_eq!(gone, [100, 80, 60, 255, 100, 80, 60, 0]);
        let red = lay(&skin(), Some(&mask), rect, Look { red: true, whole: false });
        assert_eq!(red[..4], [100, 80, 60, 255], "nothing painted there");
        assert!(red[4] > 150 && red[7] == 255, "red and still there: {red:?}");
    }

    /// The pointer finds the hidden spots of the skin being drawn on, and
    /// only of that one.
    #[test]
    fn only_the_painted_skin_is_painted_on() {
        let mut world = World::new(std::sync::Arc::new(avatar::AvatarLibrary::load()));
        let shown = Uuid::from_u128(7);
        let bakes = HashMap::from([(Region::Upper.bake(), shown)]);
        world.preview_bakes(bakes.clone());
        assert!(!world.paints_on(shown), "the wearable editor's preview");
        world.paint_bakes(bakes);
        assert!(world.paints_on(shown) && !world.paints_on(Uuid::nil()));
        world.preview_bakes(HashMap::new());
        assert!(!world.paints_on(shown), "the drawing is over");
    }

    #[test]
    fn the_whole_body_ignores_the_worn_alphas() {
        let mut worn = skin();
        worn[3] = 0;
        let rect = Rect { x: 0, y: 0, w: 1, h: 1 };
        assert_eq!(lay(&worn, None, rect, Look::default())[3], 0);
        assert_eq!(lay(&worn, None, rect, Look { red: false, whole: true })[3], 255);
    }

    #[test]
    fn a_skin_of_another_size_is_brought_to_the_masks() {
        let small = skin_of([2, 2], &[7; 16]).expect("made larger");
        assert_eq!(small.len(), SIZE * SIZE * 4);
        assert!(small.iter().all(|v| *v == 7));
        assert!(skin_of([2, 2], &[7; 3]).is_none(), "too few pixels");
    }
}
