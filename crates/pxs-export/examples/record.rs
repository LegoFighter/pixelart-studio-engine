//! Plays a game folder without a window and keeps its frames, for moving pictures on the site:
//! `cargo run --release -p pxs-export --example record -- <game dir> <out dir> <w>x<h> <first step> <frames> [every n-th step] [key:from:to …]`
use std::path::Path;

fn read(dir: &Path, base: &Path, into: &mut pxs_runtime::MemSource) {
    for e in std::fs::read_dir(dir).expect("the game's folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            read(&p, base, into);
        } else if let Ok(data) = std::fs::read(&p) {
            into.0.insert(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"), data);
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    assert!(a.len() >= 5, "usage: record <game dir> <out dir> <w>x<h> <first step> <frames> [every] [key:from:to …]");
    let (dir, out) = (Path::new(&a[0]), Path::new(&a[1]));
    let (w, h) = a[2].split_once('x').expect("<w>x<h>");
    let (w, h): (u32, u32) = (w.parse().unwrap(), h.parse().unwrap());
    let (first, count): (u32, u32) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let every: u32 = a.get(5).map_or(2, |v| v.parse().unwrap());
    let keys: Vec<(String, u32, u32)> = a
        .iter()
        .skip(6)
        .map(|k| {
            let p: Vec<&str> = k.split(':').collect();
            (p[0].to_string(), p[1].parse().unwrap(), p[2].parse().unwrap())
        })
        .collect();
    let mut src = pxs_runtime::MemSource::default();
    read(dir, dir, &mut src);
    // (another view of the same game: as wide and high as the picture is wanted)
    let mut def: serde_json::Value = serde_json::from_slice(&src.0["game.json"]).expect("game.json");
    def["width"] = w.into();
    def["height"] = h.into();
    src.0.insert("game.json".into(), serde_json::to_vec(&def).unwrap());
    let mut rt = pxs_runtime::Runtime::load(std::rc::Rc::new(src)).expect("the game");
    std::fs::create_dir_all(out).unwrap();
    let (mut input, mut n) = (pxs_runtime::Input::default(), 0);
    for i in 0..first + count * every {
        for (k, from, to) in &keys {
            if *to == i {
                input.key_up(k);
            }
            if *from == i {
                input.key_down(k);
            }
        }
        rt.frame(1.0 / 60.0, &mut input);
        rt.take_sounds();
        rt.take_log();
        if let Some(e) = &rt.error {
            panic!("step {i}: {e:?}");
        }
        if i >= first && (i - first) % every == 0 {
            let (w, h, _) = rt.size();
            let mut f = pxs_runtime::Frame::new(w, h);
            rt.render(&mut f);
            std::fs::write(out.join(format!("{n:04}.png")), f.image().to_png()).unwrap();
            n += 1;
        }
    }
    println!("{n} frames in {}", out.display());
}
