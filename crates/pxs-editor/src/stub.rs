//! pixelart.studio on this machine, for the tests: a listener on 127.0.0.1 that answers what the test says and keeps
//! what it was asked. No test reaches the server itself.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// A request as the stand-in saw it.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// its first line: "GET /games/rules.txt HTTP/1.1"
    pub line: String,
    /// its Authorization header
    pub auth: String,
    pub body: Vec<u8>,
}

impl Seen {
    pub fn method(&self) -> &str {
        self.line.split_whitespace().next().unwrap_or("")
    }

    /// The path, with what follows a question mark.
    pub fn path(&self) -> &str {
        self.line.split_whitespace().nth(1).unwrap_or("")
    }

    /// The path alone.
    pub fn at(&self) -> &str {
        self.path().split('?').next().unwrap_or("")
    }

    /// The body, as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

pub type Asked = Arc<Mutex<Vec<Seen>>>;

/// Starts a stand-in: each request is answered with `answer`'s (status, content type, body). Returns its address
/// (http://127.0.0.1:<port>) and the requests it got, in their order.
pub fn site(answer: impl Fn(&Seen) -> (u16, &'static str, String) + Send + 'static) -> (String, Asked) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen: Asked = Arc::new(Mutex::new(vec![]));
    let kept = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut r = BufReader::new(s);
            let (mut head, mut req, mut len) = (String::new(), Seen::default(), 0usize);
            while r.read_line(&mut head).is_ok_and(|n| n > 0) && head != "\r\n" {
                let line = head.trim_end().to_string();
                if req.line.is_empty() {
                    req.line = line;
                } else if let Some((k, v)) = line.split_once(':') {
                    match k.to_ascii_lowercase().as_str() {
                        "content-length" => len = v.trim().parse().unwrap_or(0),
                        "authorization" => req.auth = v.trim().to_string(),
                        _ => {}
                    }
                }
                head.clear();
            }
            req.body = vec![0; len];
            let _ = r.read_exact(&mut req.body);
            let (status, kind, body) = answer(&req);
            kept.lock().unwrap().push(req);
            let _ = r.get_mut().write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
        }
    });
    (base, seen)
}
