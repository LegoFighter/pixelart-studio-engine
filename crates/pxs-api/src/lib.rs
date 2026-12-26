//! How the desktop engine talks to pixelart.studio, and what it keeps on the machine: the key in the OS keychain,
//! pictures and the game's own files in an encrypted cache. `fetch` alone goes elsewhere, for a file the maker asked for.
//! Nothing here knows the px engine: the server draws.

pub mod cache;
pub mod client;
pub mod fetch;
pub mod posting;
pub mod secrets;
pub mod store;
pub mod types;

pub use client::{ApiError, Client};
pub use types::*;

/// The app's version, shown as "Alpha" everywhere it is named.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PRODUCT: &str = "pixelart.studio Engine — Alpha";
pub const DEFAULT_SERVER: &str = "https://pixelart.studio";

/// Bytes as base64, for a picture inside JSON.
pub fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(ABC[(n >> 18 & 63) as usize] as char);
        out.push(ABC[(n >> 12 & 63) as usize] as char);
        out.push(if c.len() > 1 { ABC[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { ABC[(n & 63) as usize] as char } else { '=' });
    }
    out
}
