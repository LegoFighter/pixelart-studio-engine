//! `pxs-player <file>.pxge` plays a save file as it plays the game's folder, and says in words why it cannot.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out);
        } else {
            out.insert(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(&p).unwrap());
        }
    }
}

#[test]
fn a_save_file_plays_as_its_folder_does() {
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample-game");
    let mut files = BTreeMap::new();
    walk(&sample, &sample, &mut files);
    let header = pxs_pxge::Header { engine: "0.1.0-alpha".into(), name: "Sample".into(), created: 1, saved: 2, ..Default::default() };
    let bytes = pxs_pxge::write(&pxs_pxge::Game { header, picture: vec![], clip: vec![], files }).unwrap();
    let dir = std::env::temp_dir().join(format!("pxs-player-pxge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.pxge");
    std::fs::write(&file, &bytes).unwrap();
    let player = env!("CARGO_BIN_EXE_pxs-player");
    let shot = |game: &Path, out: &Path| Command::new(player).arg(game).args(["--shot", out.to_str().unwrap(), "--frames", "30"]).output().unwrap();
    let (from_file, from_folder) = (dir.join("file.png"), dir.join("folder.png"));
    let run = shot(&file, &from_file);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(shot(&sample, &from_folder).status.success());
    assert_eq!(std::fs::read(&from_file).unwrap(), std::fs::read(&from_folder).unwrap(), "another picture than the folder's");
    // nothing of the save file was unpacked beside it
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names.len(), 3, "{names:?}");

    // a file cut off, and one that is no save file: words and no picture
    let cut = dir.join("cut.pxge");
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    let run = shot(&cut, &dir.join("cut.png"));
    assert!(!run.status.success() && String::from_utf8_lossy(&run.stderr).contains("damaged or incomplete"), "{}", String::from_utf8_lossy(&run.stderr));
    let other = dir.join("other.pxge");
    std::fs::write(&other, b"not a game at all").unwrap();
    let run = shot(&other, &dir.join("other.png"));
    assert!(!run.status.success() && String::from_utf8_lossy(&run.stderr).contains("not a save file"), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!dir.join("cut.png").exists() && !dir.join("other.png").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
