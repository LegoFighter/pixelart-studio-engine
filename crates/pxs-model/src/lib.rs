//! Compiled pixelart.studio models and the side-view rasteriser.
//!
//! A game carries its models as `.pxm` files, compiled from pixelart.studio's `.px` source by the engine
//! behind it (a Go program that is not part of this repository). They hold no source text: ops and attributes are numbers, expressions a small
//! stack code over the loop time `t`, material names hashes. Drawing happens at run time, from the math, so that
//! animation time, time of day, season, outline, ramps, ground, lights and the project palette can all change per
//! frame. The pictures are those of the Go engine's `side.Eval`, pixel for pixel (see `tests/golden.rs`).
//!
//! ```no_run
//! let model = pxs_model::Model::read(&std::fs::read("hero.pxm").unwrap()).unwrap();
//! let frame = model.render(&pxs_model::RenderOpts { anim: "walk".into(), t: 0.25, ..Default::default() });
//! assert_eq!(frame.image.rgba.len(), (frame.image.w * frame.image.h * 4) as usize);
//! ```

mod builtin;
mod gomath;
mod model;
mod palette;
mod render;

pub use model::{Error, Model};
pub use render::{Image, Render, RenderOpts, Resolver};
