//! Lists the book: every book/<game>/<name>.lua that has its picture beside it becomes a line of `LIST`, embedded
//! with include_str! and include_bytes! as the runtime embeds its recipes. Adding an example is adding its files.

use std::path::Path;
use std::{env, fs};

fn names(dir: &Path, keep: impl Fn(&Path) -> bool) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).filter(|p| keep(p)).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect())
        .unwrap_or_default();
    out.sort();
    out
}

fn main() {
    println!("cargo:rerun-if-changed=book");
    println!("cargo:rerun-if-changed=build.rs");
    let book = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("book");
    let mut list = String::from("&[\n");
    for game in names(&book, |p| p.is_dir()) {
        let dir = book.join(&game);
        for name in names(&dir, |p| p.extension().is_some_and(|e| e == "lua")) {
            // (an example without its picture is not in the book yet; the test names it)
            if !dir.join(format!("{name}.png")).is_file() {
                continue;
            }
            let file = |ext: &str| format!("concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/book/{game}/{name}.{ext}\")");
            list.push_str(&format!("    (\"{game}\", \"{name}\", include_str!({}), include_bytes!({})),\n", file("lua"), file("png")));
        }
    }
    list.push(']');
    let out = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("list.rs");
    fs::write(out, list).expect("the list of the book");
}
