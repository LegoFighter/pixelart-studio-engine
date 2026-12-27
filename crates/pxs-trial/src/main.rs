//! `pxs-trial serve <socket>` tries one game after the other for the site, each in a process of its own that ends with it.
//! `pxs-trial run` is that process: the game comes in on its standard input, the answer goes out on its standard output.
//! `pxs-trial engine` prints which Engine it is.
//!
//! The game is a stranger's. Its Lua has no way to a file, a program or the network to begin with (`guard.rs` of the
//! runtime), and an end to its steps and its memory. Beyond that this process can do nothing worth having: before the
//! first line of the game runs it has given up every call to the system but those for memory, time and its answer
//! (`shut_in`), it may neither open nor write a file, and it runs in a container without a network, without a folder and
//! without a secret. When it takes too long it is ended, and nothing is said about the game.

#[cfg(target_os = "linux")]
mod shut;

#[cfg(target_os = "linux")]
fn main() {
    use std::io::{stdin, stdout, Read};
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run"] => {
            shut::limits();
            // (one game and its end: whatever comes behind it is not read)
            let game = pxs_trial::files(&mut std::io::BufReader::new(stdin().lock().take(pxs_trial::MOST as u64 * 2)));
            let (game, asked) = game.unwrap_or_else(|e| end(&e.to_string()));
            shut::time(asked.is_some());
            shut::shut_in().unwrap_or_else(|e| end(&format!("cannot shut the game in: {e}")));
            let o = match asked {
                Some(steps) => pxs_trial::played(game, &steps, env!("PXS_ENGINE")),
                None => pxs_trial::attempt(game, env!("PXS_ENGINE")),
            };
            pxs_trial::tell(&mut stdout().lock(), &o).unwrap_or_else(|e| end(&e.to_string()));
        }
        ["serve", socket] => shut::serve(socket).unwrap_or_else(|e| end(&format!("{socket}: {e}"))),
        ["engine"] => println!("{}", env!("PXS_ENGINE")),
        _ => end("usage: pxs-trial serve <socket> | run | engine"),
    }
}

#[cfg(target_os = "linux")]
fn end(why: &str) -> ! {
    eprintln!("pxs-trial: {why}");
    std::process::exit(2)
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("pxs-trial runs on Linux: it shuts a game in with what that has");
}
