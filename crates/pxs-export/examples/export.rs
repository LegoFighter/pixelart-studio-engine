//! Exports a game folder from the command line, as the editor's Export does:
//! `cargo run -p pxs-export --example export -- <game dir> <target: web|linux-x86_64|…> <out dir> [player]`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: export <game dir> <target> <out dir> [player binary]");
        std::process::exit(2);
    }
    let t = pxs_export::Target::from_key(&a[2]).unwrap_or_else(|| panic!("no target {}", a[2]));
    match pxs_export::export(std::path::Path::new(&a[1]), t, a.get(4).map(std::path::Path::new), std::path::Path::new(&a[3])) {
        Ok(e) => println!("{}", e.archive.display()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
