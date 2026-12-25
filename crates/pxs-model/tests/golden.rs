//! Pixel parity with the Go engine: every case in tests/golden/cases.txt is drawn from its .pxm and compared with the
//! PNG the Go engine's `side.Eval` drew. (That engine is not part of this repository; its pictures are.)

use pxs_model::{Model, RenderOpts};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The fixtures; PXS_GOLDEN_DIR points the test at another set written the same way.
fn dir() -> PathBuf {
    match std::env::var_os("PXS_GOLDEN_DIR") {
        Some(d) => PathBuf::from(d),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden"),
    }
}

fn load(slug: &str) -> Option<Arc<Model>> {
    let b = std::fs::read(dir().join(format!("{slug}.pxm"))).ok()?;
    Some(Arc::new(Model::read(&b).expect("a golden model reads")))
}

fn png(path: &Path) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    let (w, h) = (info.width, info.height);
    // Go's encoder writes an opaque picture as RGB and keeps RGBA otherwise; transparent pixels are all zero
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        other => panic!("{}: unexpected PNG colour type {other:?}", path.display()),
    };
    (w, h, rgba)
}

#[test]
fn every_case_matches_go_exactly() {
    let cases = std::fs::read_to_string(dir().join("cases.txt")).unwrap();
    let resolve = |slug: &str| load(slug);
    let mut failed = vec![];
    let mut n = 0;
    for line in cases.lines().filter(|l| !l.trim().is_empty()) {
        let kv: HashMap<&str, &str> = line.split(' ').filter_map(|f| f.split_once('=')).collect();
        let get = |k: &str| kv.get(k).copied().unwrap_or("");
        let model = load(get("model")).expect("model");
        let palette = get("palette")
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|p| {
                let (k, v) = p.split_once(':').unwrap();
                (k.to_string(), v.to_string())
            })
            .collect();
        let opts = RenderOpts {
            anim: get("anim").into(),
            t: get("t").parse().unwrap_or(0.0),
            flip: get("flip") == "1",
            time: get("time").into(),
            season: get("season").into(),
            outline: get("outline").into(),
            ramps: get("ramps").into(),
            ground: get("ground").into(),
            lights: get("lights").parse().ok(),
            crop: get("crop") == "1",
            pad: get("pad").parse().unwrap_or(0),
            palette,
            resolve: Some(&resolve),
        };
        let out = model.render(&opts);
        let name = get("name");
        let (w, h, want) = png(&dir().join(format!("{name}.png")));
        n += 1;
        let size = (out.image.w, out.image.h) == (w, h);
        let anchor = (out.anchor_x.to_string(), out.anchor_y.to_string()) == (get("ax").into(), get("ay").into());
        let lights = out.lights.to_string() == get("lights_n");
        let diff = if size { out.image.rgba.chunks(4).zip(want.chunks(4)).filter(|(a, b)| a != b).count() } else { 0 };
        if !size || !anchor || !lights || diff > 0 {
            failed.push(format!(
                "{name}: size {}x{} (go {w}x{h}), anchor {},{} (go {},{}), lights {} (go {}), {diff} pixels differ",
                out.image.w,
                out.image.h,
                out.anchor_x,
                out.anchor_y,
                get("ax"),
                get("ay"),
                out.lights,
                get("lights_n")
            ));
        }
    }
    assert!(n > 0, "no cases");
    assert!(failed.is_empty(), "{} of {n} cases differ from Go:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn garbage_is_refused() {
    assert_eq!(Model::read(b"nope"), Err(pxs_model::Error::NotAModel));
    assert_eq!(Model::read(b"PXSM\x09"), Err(pxs_model::Error::Version(9)));
    assert_eq!(Model::read(b"PXSM\x03"), Err(pxs_model::Error::Version(3)));
    assert!(Model::read(b"PXSM\x01\xff\xff").is_err());
    let good = std::fs::read(dir().join("ops-shapes.pxm")).unwrap();
    for cut in [5, good.len() / 2, good.len() - 1] {
        assert!(Model::read(&good[..cut]).is_err(), "a model cut at {cut} reads");
    }
}

/// A model without sky, stars or halo is written as version 1, one with them as version 2; both read.
#[test]
fn both_versions_read() {
    for (slug, version) in [("ops-fx", 1), ("ship-lantern-side", 1), ("ops-glow", 2), ("ops-sky", 2)] {
        let b = std::fs::read(dir().join(format!("{slug}.pxm"))).unwrap();
        assert_eq!(b[4], version, "{slug}");
        assert!(Model::read(&b).is_ok(), "{slug}");
    }
}

#[test]
fn model_info() {
    let m = load("ops-fx").unwrap();
    assert_eq!(m.anims(), ["burst", "bolt"]);
    assert!(m.is_once("burst"));
    assert_eq!(m.canvas(), (160, 112));
    assert_eq!(m.origin(), (80, 56));
    assert_eq!(m.frames(), 12);
}
