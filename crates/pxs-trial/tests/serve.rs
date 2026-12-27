//! The whole way, as the site goes it: a socket, one game after the other, each in a process of its own.
#![cfg(target_os = "linux")]
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Ends(Child);
impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn ask(socket: &std::path::Path, main: &str) -> Vec<u8> {
    let mut line = UnixStream::connect(socket).unwrap();
    let mut b = pxs_trial::MAGIC.to_vec();
    for (n, d) in [("game.json", r#"{"name": "T", "width": 64, "height": 32}"#), ("scripts/main.lua", main)] {
        for part in [n, d] {
            b.extend((part.len() as u32).to_le_bytes());
            b.extend(part.as_bytes());
        }
    }
    b.extend(0u32.to_le_bytes());
    line.write_all(&b).unwrap();
    line.shutdown(Shutdown::Write).unwrap();
    let mut out = Vec::new();
    line.read_to_end(&mut out).unwrap();
    out
}

#[test]
fn one_game_after_the_other() {
    let socket = std::env::temp_dir().join(format!("pxs-trial-{}.sock", std::process::id()));
    let _server = Ends(Command::new(env!("CARGO_BIN_EXE_pxs-trial")).arg("serve").arg(&socket).spawn().unwrap());
    let begun = Instant::now();
    while UnixStream::connect(&socket).is_err() {
        assert!(begun.elapsed() < Duration::from_secs(10), "it does not open");
        std::thread::sleep(Duration::from_millis(20));
    }
    let answer = |out: &[u8]| -> serde_json::Value { serde_json::from_slice(out.split(|b| *b == b'\n').next().unwrap()).unwrap() };
    let good = ask(&socket, "function draw() gfx.clear('#fff') end");
    let head = good.iter().position(|b| *b == b'\n').unwrap() + 1;
    assert!(answer(&good)["runs"] == true && good[head..].starts_with(b"\x89PNG"));
    let bad = ask(&socket, "function init() nothing() end");
    assert!(answer(&bad)["runs"] == false && bad.ends_with(b"\n"));
    // one that hangs inside a single call of Lua's own library is ended, says nothing, and the next one is tried
    assert_eq!(ask(&socket, "function update() string.rep('a', 5000000):find(('.-'):rep(30) .. 'b') end"), b"");
    assert_eq!(answer(&ask(&socket, "function draw() end"))["runs"], true);
    let _ = std::fs::remove_file(&socket);
}
