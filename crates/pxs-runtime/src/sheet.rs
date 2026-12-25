//! Sprite sheets as pixelart.studio renders them: a row for every side, a column for every frame.

use serde::Deserialize;
use std::collections::HashMap;
use std::rc::Rc;

/// The most pixels the pictures of a game have together once they are read, each picture counted once: 4 bytes a pixel,
/// so 512 MB. (The sample game, 16 sheets, has 4.3 million; the web player has 2 GB in all.)
pub const PIXELS_MOST: u64 = 128_000_000;
/// The most assets and animations a game names in game.json.
pub const ANIMS_MOST: usize = 10_000;

/// Why a game with more pixels than that does not start.
pub fn too_many_pixels() -> String {
    format!("the game's pictures are larger than the Engine takes: {} million pixels together are the most", PIXELS_MOST / 1_000_000)
}

/// An RGBA picture.
#[derive(Clone, Debug)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// How wide and high a PNG says it is, without reading its pixels.
    pub fn size_of(png: &[u8]) -> Result<(u32, u32), String> {
        let reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().map_err(|e| format!("png: {e}"))?;
        Ok(reader.info().size())
    }

    /// Decodes a PNG of any colour type into RGBA. One of more than `PIXELS_MOST` pixels is refused before anything is
    /// set aside for them.
    pub fn from_png(data: &[u8]) -> Result<Image, String> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(data));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().map_err(|e| format!("png: {e}"))?;
        let (w, h) = reader.info().size();
        if w as u64 * h as u64 > PIXELS_MOST {
            return Err(format!("png: {w} × {h} pixels are too many"));
        }
        let mut buf = vec![0; reader.output_buffer_size().ok_or("png: too large")?];
        let info = reader.next_frame(&mut buf).map_err(|e| format!("png: {e}"))?;
        let (w, h) = (info.width, info.height);
        let px = (w * h) as usize;
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf[..px * 4].to_vec(),
            png::ColorType::Rgb => buf[..px * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            png::ColorType::GrayscaleAlpha => buf[..px * 2].chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
            png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::Indexed => return Err("png: palette not expanded".into()),
        };
        Ok(Image { w, h, rgba })
    }

    /// Encodes the picture as PNG.
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.w, self.h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().expect("png header");
            wr.write_image_data(&self.rgba).expect("png data");
        }
        out
    }
}

/// The pictures and the sheets' data a game's animations name: each file is read once, however many animations name
/// it, and all pictures together have at most `PIXELS_MOST` pixels.
#[derive(Default)]
pub struct Pictures {
    images: HashMap<String, Rc<Image>>,
    metas: HashMap<String, Rc<SheetMeta>>,
    /// the pixels of all the pictures read
    pub pixels: u64,
}

impl Pictures {
    pub fn image(&mut self, path: &str, src: &dyn crate::Source) -> Result<Rc<Image>, String> {
        if let Some(i) = self.images.get(path) {
            return Ok(i.clone());
        }
        let data = src.read(path)?;
        let (w, h) = Image::size_of(&data).map_err(|e| format!("{path}: {e}"))?;
        if self.pixels + w as u64 * h as u64 > PIXELS_MOST {
            return Err(too_many_pixels());
        }
        let img = Rc::new(Image::from_png(&data).map_err(|e| format!("{path}: {e}"))?);
        self.pixels += w as u64 * h as u64;
        self.images.insert(path.to_string(), img.clone());
        Ok(img)
    }

    pub fn meta(&mut self, path: &str, src: &dyn crate::Source) -> Result<Rc<SheetMeta>, String> {
        if let Some(m) = self.metas.get(path) {
            return Ok(m.clone());
        }
        let m: Rc<SheetMeta> = Rc::new(serde_json::from_slice(&src.read(path)?).map_err(|e| format!("{path}: {e}"))?);
        self.metas.insert(path.to_string(), m.clone());
        Ok(m)
    }
}

/// What the server says about a sheet (`sheet.json`); fields not needed here are ignored.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct SheetMeta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    pub cell: [u32; 2],
    #[serde(default)]
    pub anchor: Option<[i32; 2]>,
    #[serde(default)]
    pub directions: Vec<String>,
    #[serde(default = "one")]
    pub frames: u32,
    #[serde(default = "eight")]
    pub fps: u32,
    #[serde(default)]
    pub r#loop: Option<bool>,
}

fn one() -> u32 {
    1
}
fn eight() -> u32 {
    8
}

/// A sheet ready to draw. Several sheets may show one picture: it is held once.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub image: Rc<Image>,
    pub cell: [u32; 2],
    pub anchor: [i32; 2],
    pub sides: u32,
    pub frames: u32,
    pub fps: f32,
    pub looped: bool,
}

impl Sheet {
    pub fn new(image: impl Into<Rc<Image>>, meta: &SheetMeta) -> Result<Sheet, String> {
        let image = image.into();
        let [cw, ch] = meta.cell;
        if cw == 0 || ch == 0 {
            return Err("sheet: empty cell".into());
        }
        let sides = (image.h / ch).max(1);
        let frames = meta.frames.clamp(1, (image.w / cw).max(1));
        Ok(Sheet {
            image,
            cell: meta.cell,
            anchor: meta.anchor.unwrap_or([cw as i32 / 2, ch as i32 - 1]),
            sides,
            frames,
            fps: meta.fps.max(1) as f32,
            looped: meta.r#loop.unwrap_or(true),
        })
    }

    /// The frame shown `t` seconds into the animation.
    pub fn frame_at(&self, t: f32, fps: Option<f32>) -> u32 {
        let n = (t.max(0.0) * fps.unwrap_or(self.fps)).floor() as u32;
        if self.looped { n % self.frames } else { n.min(self.frames - 1) }
    }
}
