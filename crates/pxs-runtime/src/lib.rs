//! The runtime of games made with the pixelart.studio Engine: it loads an exported game (rendered sheets, compiled
//! models, a scene, the maker's Lua) and runs it into a pixel frame. It holds nothing of the px engine's source or
//! language: a compiled model is numbers, drawn by `pxs-model`; exports contain only this.

mod arabic;
mod controls;
pub mod agent;
pub mod day;
pub mod depth;
pub mod font;
pub mod game;
pub mod gfx;
pub mod glide;
mod guard;
pub mod han;
mod hands;
mod hebrew;
mod hindi;
pub mod input;
mod kana;
mod letters;
mod lua_api;
mod lua_data;
mod lua_depth;
mod lua_gfx;
mod lua_many;
mod lua_music;
mod lua_save;
mod lua_sheet;
pub mod made;
mod lua_sound;
pub mod models;
pub mod hold;
mod order;
pub mod music;
pub mod pixelcore;
pub mod preview;
pub mod recipes;
pub mod rules;
pub mod runtime;
mod thai;
pub mod saves;
pub mod sheet;
pub mod synth;
pub mod tongue;
pub mod unique;
mod zoom;

pub use game::{AnimDef, AssetDef, DirSource, GameDef, Idea, MemSource, Placed, Said, Shot, ShotKey, Source};
pub use gfx::Frame;
pub use glide::Glide;
pub use input::Input;
pub use lua_api::{parses, TAKEN_OUT};
pub use preview::Preview;
pub use lua_sound::{built_in as built_in_sounds, built_in_source as built_in_sounds_source};
pub use runtime::{Runtime, SoundEvent};
pub use unique::Unique;

/// The runtime's version, as the player shows it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
