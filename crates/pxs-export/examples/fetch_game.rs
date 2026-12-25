//! Fetches assets of a project into a game folder (atlas/ and game.json), as the editor does before an export.
//!   PXS_SERVER=… PXS_KEY=pxs_… cargo run -p pxs-export --example fetch_game -- <project> <dir> [slug …]

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (project, dir) = (&a[0], std::path::Path::new(&a[1]));
    let c = pxs_api::Client::new(&std::env::var("PXS_SERVER").expect("PXS_SERVER"), std::env::var("PXS_KEY").ok());
    let p = c.project(project).expect("project");
    let want: Vec<&String> = a[2..].iter().collect();
    let assets: Vec<_> = p.assets.into_iter().filter(|x| want.is_empty() || want.contains(&&x.slug)).collect();
    let defs = pxs_export::assets::fetch(&c, project, &assets, dir, None).expect("sheets");
    let def = pxs_export::assets::merge(dir, &p.name, defs).expect("game.json");
    println!("{} assets in {}", def.assets.len(), dir.display());
}
