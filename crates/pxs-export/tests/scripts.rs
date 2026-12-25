//! `scripts/check-secrets.sh`, which every build runs over its binaries before they are handed on.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

// It says "clean" only of what it has read, and finds a word also at the very start of a large file.
#[test]
fn check_secrets_calls_nothing_clean_that_it_has_not_read() {
    let dir = std::env::temp_dir().join(format!("pxs-secrets-script-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str, data: Vec<u8>| {
        std::fs::write(dir.join(name), data).unwrap();
        dir.join(name)
    };
    let rest = b"an ordinary text of a program\0".repeat(200_000);
    let clean = file("clean", rest.clone());
    let early = file("early", [b"#! recipe cottage\0".as_slice(), &rest].concat());
    let empty = file("empty", vec![]);
    let gone = dir.join("not-built");
    let run = |names: &[&Path]| {
        let out = Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-secrets.sh")).args(names).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
    };
    let (ok, said) = run(&[&clean]);
    assert!(ok && said.contains("clean (1)"), "{said}");
    for (names, words) in [
        (vec![], "name the binaries to check"),
        (vec![gone.as_path()], "there is no "),
        (vec![clean.as_path(), gone.as_path()], "there is no "),
        (vec![empty.as_path()], "holds no text"),
        (vec![dir.as_path()], "there is no "),
        (vec![early.as_path()], "contains words of the px language"),
    ] {
        let (ok, said) = run(&names);
        assert!(!ok && said.contains(words) && !said.contains("clean ("), "{names:?}: {said}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
