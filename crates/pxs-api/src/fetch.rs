//! A file from another server than pixelart.studio, onto this computer: the maker pressed a button that says so.
//! Nothing of the person or of the Engine goes along, no key and no name; only https is taken, also on the way there
//! (servers send on to where a file lies), and no more than the caller has room for.

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// Why a file did not come.
#[derive(Debug, Clone, PartialEq)]
pub enum Lost {
    /// nobody answered, or the connection broke: what the machine says of it
    Net(String),
    /// the server had another answer than the file
    Status(u16),
    /// it is larger than the caller takes
    Large,
    /// the caller had enough
    Stopped,
    /// this computer could not keep it
    Disk(String),
}

/// Fetches `url` into the file `to`, at most `limit` bytes. `on` hears how much is here and how much it will be (where
/// the server says so), and stops it with false. What was begun and did not end is taken away again.
pub fn fetch(url: &str, to: &Path, limit: u64, on: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<u64, Lost> {
    let got = load(url, to, limit, on);
    if got.is_err() {
        let _ = std::fs::remove_file(to);
    }
    got
}

fn load(url: &str, to: &Path, limit: u64, on: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<u64, Lost> {
    let net = |e: ureq::Error| Lost::Net(e.to_string());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        // (a server on this very computer has no https: the tests' own)
        .https_only(!url.starts_with("http://127.0.0.1:"))
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        // (a slow line may take its time, a dead one may not)
        .timeout_recv_body(Some(Duration::from_secs(20 * 60)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent("Mozilla/5.0 (compatible)")
        .build()
        .into();
    let mut r = agent.get(url).call().map_err(net)?;
    if r.status().as_u16() != 200 {
        return Err(Lost::Status(r.status().as_u16()));
    }
    let whole = r.body().content_length();
    if whole.is_some_and(|n| n > limit) {
        return Err(Lost::Large);
    }
    let disk = |e: std::io::Error| Lost::Disk(e.to_string());
    let mut file = std::fs::File::create(to).map_err(disk)?;
    // (one byte more than the limit is let through: that is how a longer one is told from one that just fits)
    let mut from = r.body_mut().with_config().limit(limit + 1).reader();
    let (mut buf, mut n) = (vec![0u8; 64 << 10], 0u64);
    loop {
        if !on(n, whole) {
            return Err(Lost::Stopped);
        }
        let k = from.read(&mut buf).map_err(|e| if n >= limit { Lost::Large } else { Lost::Net(e.to_string()) })?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > limit {
            return Err(Lost::Large);
        }
        file.write_all(&buf[..k]).map_err(disk)?;
    }
    if whole.is_some_and(|w| w != n) {
        return Err(Lost::Net("the connection ended early".into()));
    }
    file.sync_all().map_err(disk)?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A server that gives every caller this answer, and what it was asked.
    fn answers(what: Vec<u8>) -> (String, std::sync::mpsc::Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut asked = vec![];
                let mut b = [0u8; 1];
                while !asked.ends_with(b"\r\n\r\n") && s.read(&mut b).is_ok_and(|n| n == 1) {
                    asked.push(b[0]);
                }
                let _ = tx.send(String::from_utf8_lossy(&asked).to_string());
                let _ = s.write_all(&what);
            }
        });
        (at, rx)
    }

    fn http(head: &str, body: &[u8]) -> Vec<u8> {
        [format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n").as_bytes(), body].concat()
    }

    #[test]
    fn a_file_comes_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("pxs-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let to = dir.join("file");
        let body = vec![7u8; 100_000];
        let (at, asked) = answers(http("200 OK\r\nContent-Length: 100000", &body));
        let mut last = (0, None);
        let mut on = |n, of| {
            last = (n, of);
            true
        };
        assert_eq!(fetch(&at, &to, 100_000, &mut on), Ok(100_000));
        assert_eq!((last, std::fs::read(&to).unwrap()), ((100_000, Some(100_000)), body.clone()));
        // (nothing in the request says who asks, or with what)
        let asked = asked.recv().unwrap().to_lowercase();
        assert!(!asked.contains("pixelart") && !asked.contains("engine") && !asked.contains("authorization"), "{asked}");

        // too large, said beforehand and found out on the way; stopped; ended early; another answer
        let (long, _a) = answers(http("200 OK", &body));
        let (short, _b) = answers(http("200 OK\r\nContent-Length: 100001", &body));
        let (none, _c) = answers(http("404 Not Found\r\nContent-Length: 0", b""));
        assert_eq!(fetch(&at, &to, 99_999, &mut |_, _| true), Err(Lost::Large));
        assert_eq!(fetch(&long, &to, 99_999, &mut |_, _| true), Err(Lost::Large));
        assert_eq!(fetch(&at, &to, 100_000, &mut |n, _| n == 0), Err(Lost::Stopped));
        assert!(matches!(fetch(&short, &to, 200_000, &mut |_, _| true), Err(Lost::Net(_))));
        assert_eq!(fetch(&none, &to, 100_000, &mut |_, _| true), Err(Lost::Status(404)));
        assert!(!to.exists(), "what did not end is not left lying");
        // http anywhere else is not asked at all
        assert!(matches!(fetch("http://localhost:1/x", &to, 9, &mut |_, _| true), Err(Lost::Net(_))));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
