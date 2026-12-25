//! A walk through the API as the editor uses it, against a (dry) dev server:
//!   PXS_SERVER=http://127.0.0.1:8131 PXS_KEY=pxs_… cargo run -p pxs-api --example smoke -- <project> <sample-game dir>
//! It writes the sample game into that project of the dev server, never anything real.

use pxs_api::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (project, sample) = (&a[0], std::path::Path::new(&a[1]));
    let c = Client::new(&std::env::var("PXS_SERVER").unwrap(), std::env::var("PXS_KEY").ok());
    let me = c.me().expect("me");
    println!("me: {} · {} · {} credits", me.team.name, me.team.plan, me.team.credits);
    let ps = c.projects().expect("projects");
    println!("projects: {}", ps.projects.len());
    let p = c.project(project).expect("project");
    println!("project {}: {} assets", p.name, p.assets.len());
    println!("library: {} · recipes: {} · plugins in the catalogue: {}", c.library().unwrap().len(), c.recipes().unwrap().len(), c.store_categories().unwrap().iter().map(|c| c.count).sum::<u32>());
    let png = c.recipe_png("horse").expect("recipe picture");
    assert_eq!(&png[1..4], b"PNG");
    // cloud save: the sample game into the project
    for f in ["game.json", "scripts/main.lua"] {
        let data = std::fs::read(sample.join(f)).unwrap();
        let have = c.play_list(project).unwrap();
        let was = have.iter().find(|x| x.path == f).map(|x| x.sha256.clone());
        c.play_put(project, f, &data, was.as_deref()).expect("save");
        assert_eq!(c.play_get(project, f).unwrap(), data);
    }
    let stale = c.play_put(project, "scripts/main.lua", b"-- x", Some("0000"));
    println!("saving over a changed file: {:?}", stale.err().map(|e| e.status));
    assert!(c.play_put(project, "game/world.px", b"x", None).is_err(), ".px is refused");
    println!("play files: {:?}", c.play_list(project).unwrap().iter().map(|f| &f.path).collect::<Vec<_>>());
}
