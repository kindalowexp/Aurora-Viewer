//! Drawing an alpha on the body (Outfit Studio, Aurora's own): the brush
//! paints on the avatar as it stands in the world, and what is painted is
//! hidden at once, or shown in red. Saved, it is an alpha layer like any
//! other: a texture for each part of the body painted, uploaded at the
//! grid's price, in a layer of the user's own.
//!
//! - `surface`: the body as a surface in space, whatever body is worn;
//! - `canvas`: the masks, the brush and undo;
//! - `show`: the worn skin with the masks on it, live on the avatar;
//! - `aside`: what the avatar wears set aside while drawing;
//! - `save`: the textures and the layer.
//!
//! The mode itself is `app::alpha_paint`, its panel
//! `ui::outfit_studio::paint`; the card an alpha was drawn for is kept by
//! `world::outfit_studio::drawn_alphas`.

pub mod aside;
pub mod canvas;
pub mod save;
pub mod show;
pub mod surface;
