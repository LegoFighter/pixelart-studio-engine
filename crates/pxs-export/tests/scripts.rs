//! The checks in scripts/ that every build runs: `check-secrets.sh` over its binaries before they are handed on, and
//! `check-deps.sh` over what the runtime and the player depend on.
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

// It says the two stand alone only where cargo has said so: not of one that fails, says nothing, or names the editor.
#[test]
fn check_deps_does_not_pass_when_cargo_fails() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("pxs-deps-script-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |name: &str, does: &str| {
        let cargo = dir.join(name);
        std::fs::write(&cargo, format!("#!/bin/sh\n{does}\n")).unwrap();
        std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = Command::new("bash").arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-deps.sh")).env("CARGO", &cargo).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string())
    };
    // ($4: the crate that is asked about)
    let (ok, said) = run("fine", r#"echo "$4 v0.1.0"; echo "mlua v0.11.0""#);
    assert!(ok && said.contains("stand alone"), "{said}");
    for (name, does, words) in [
        ("fails", "echo 'error: no such lock file' >&2; exit 101", "cargo tree failed"),
        ("half", r#"echo "$4 v0.1.0"; exit 101"#, "cargo tree failed"),
        ("silent", "exit 0", "said nothing"),
        ("editor", r#"echo "$4 v0.1.0"; echo "pxs-editor v0.1.0 (/x)""#, "must not"),
    ] {
        let (ok, said) = run(name, does);
        assert!(!ok && said.contains(words) && !said.contains("stand alone"), "{name}: {said}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
