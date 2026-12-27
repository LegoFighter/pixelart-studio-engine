//! What Linux has to shut a process in: limits, a filter on the calls to the system, and somebody beside it with a clock.
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A game's process gets this long from its start to its answer, however slow the computer is: less where it is only
/// started, which `time` says to the processor's own clock.
const PATIENCE: Duration = Duration::from_secs(15);
const STARTED: u64 = 8;
/// Its memory: the runtime takes 256 MB for Lua at the most, and the files and pictures come beside that.
const MEMORY: u64 = 512 << 20;

/// Before anything of the game is read: no file written, no core left, little memory, few files open, and last in the line
/// for the processor.
pub fn limits() {
    // (where memory runs out, this process goes first and not the one that waits for it)
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
    let set = |what, most: u64| {
        let l = libc::rlimit { rlim_cur: most as _, rlim_max: most as _ };
        unsafe { libc::setrlimit(what, &l) };
    };
    set(libc::RLIMIT_AS, MEMORY);
    set(libc::RLIMIT_FSIZE, 0);
    set(libc::RLIMIT_CORE, 0);
    set(libc::RLIMIT_NOFILE, 8);
    unsafe { libc::nice(15) };
}

/// How long it may calculate, before the first line of the game: one that is played has more to do.
pub fn time(played: bool) {
    let most = if played { PATIENCE.as_secs() } else { STARTED };
    unsafe { libc::setrlimit(libc::RLIMIT_CPU, &libc::rlimit { rlim_cur: most as _, rlim_max: most as _ }) };
}

#[cfg(target_arch = "x86_64")]
const ARCH: u32 = 0xC000_003E;
#[cfg(target_arch = "aarch64")]
const ARCH: u32 = 0xC000_00B7;

/// From here on the system answers only what a calculation needs. Everything else fails as if it were forbidden (EPERM),
/// which no game notices; memory that can be run as a program is refused too.
pub fn shut_in() -> io::Result<()> {
    const LOAD: u16 = (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16;
    const IS: u16 = (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16;
    const HAS: u16 = (libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K) as u16;
    const SAY: u16 = (libc::BPF_RET | libc::BPF_K) as u16;
    let line = |code, k| libc::sock_filter { code, jt: 0, jf: 0, k };
    let jump = |code, k, jt, jf| libc::sock_filter { code, jt, jf, k };
    let (yes, no, die) = (line(SAY, libc::SECCOMP_RET_ALLOW), line(SAY, libc::SECCOMP_RET_ERRNO | libc::EPERM as u32), line(SAY, libc::SECCOMP_RET_KILL_PROCESS));

    // struct seccomp_data: the call's number at 0, the kind of processor at 4, the arguments from 16 on, eight bytes each
    let mut f = vec![line(LOAD, 4), jump(IS, ARCH, 1, 0), die, line(LOAD, 0)];
    #[cfg(target_arch = "x86_64")]
    f.extend([jump(HAS, 0x4000_0000, 0, 1), die]); // (the other table of numbers, x32)
    for call in [libc::SYS_mmap, libc::SYS_mprotect] {
        f.extend([jump(IS, call as u32, 0, 4), line(LOAD, 16 + 2 * 8), jump(HAS, libc::PROT_EXEC as u32, 0, 1), no, yes]);
    }
    let open = [
        libc::SYS_read, libc::SYS_write, libc::SYS_writev, libc::SYS_close, libc::SYS_brk, libc::SYS_munmap, libc::SYS_mremap, libc::SYS_madvise,
        libc::SYS_futex, libc::SYS_clock_gettime, libc::SYS_gettimeofday, libc::SYS_getrandom, libc::SYS_sched_yield, libc::SYS_rt_sigreturn,
        libc::SYS_rt_sigaction, libc::SYS_rt_sigprocmask, libc::SYS_sigaltstack, libc::SYS_exit, libc::SYS_exit_group,
    ];
    for call in open {
        f.extend([jump(IS, call as u32, 0, 1), yes]);
    }
    f.push(no);
    let program = libc::sock_fprog { len: f.len() as u16, filter: f.as_mut_ptr() };
    let done = |r: libc::c_int| if r == 0 { Ok(()) } else { Err(io::Error::last_os_error()) };
    unsafe {
        done(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0))?;
        done(libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program as *const _))
    }
}

/// One game after the other. Whoever is next waits in the line of the socket.
pub fn serve(socket: &str) -> io::Result<()> {
    // (the first process of a container is asked to end and does not, unless it says how)
    extern "C" fn end(_: libc::c_int) {
        unsafe { libc::_exit(0) }
    }
    unsafe { libc::signal(libc::SIGTERM, end as *const () as libc::sighandler_t) };
    let _ = std::fs::remove_file(socket);
    let door = UnixListener::bind(socket)?;
    eprintln!("pxs-trial: engine {}, at {socket}", env!("PXS_ENGINE"));
    for line in door.incoming() {
        if let Err(e) = line.and_then(|l| one(l.into())) {
            eprintln!("pxs-trial: {e}");
        }
    }
    Ok(())
}

fn one(line: OwnedFd) -> io::Result<()> {
    let twin = |fd: &OwnedFd| -> io::Result<OwnedFd> {
        let n = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 3) };
        if n < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(n) }) }
    };
    let begun = Instant::now();
    let mut child = Command::new("/proc/self/exe").arg("run").env_clear().stdin(Stdio::from(twin(&line)?)).stdout(Stdio::from(line)).spawn()?;
    loop {
        if let Some(how) = child.try_wait()? {
            if !how.success() {
                eprintln!("pxs-trial: a game ended without an answer after {:.1} s: {how}", begun.elapsed().as_secs_f32());
            }
            return Ok(());
        }
        if begun.elapsed() > PATIENCE {
            child.kill()?;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shut in, a process still calculates and answers, and opens nothing: no file, no way out, no other program, no memory
    // that runs as one.
    #[test]
    fn nothing_leads_out() {
        // (a child of its own: the filter never comes off again. It ends with the number of the first thing that went wrong)
        let child = unsafe { libc::fork() };
        if child == 0 {
            let wrong = |n| unsafe { libc::_exit(n) };
            if shut_in().is_err() {
                wrong(1);
            }
            let refused = |r: i64| r == -1 && unsafe { *libc::__errno_location() } == libc::EPERM;
            unsafe {
                if !refused(libc::open(c"/etc/passwd".as_ptr(), libc::O_RDONLY) as i64) {
                    wrong(2);
                }
                if !refused(libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) as i64) {
                    wrong(3);
                }
                if !refused(libc::fork() as i64) {
                    wrong(4);
                }
                if !refused(libc::kill(libc::getppid(), 0) as i64) {
                    wrong(5);
                }
                let map = |prot| libc::mmap(std::ptr::null_mut(), 4096, prot, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0);
                if map(libc::PROT_READ | libc::PROT_EXEC) != libc::MAP_FAILED {
                    wrong(6);
                }
                if map(libc::PROT_READ | libc::PROT_WRITE) == libc::MAP_FAILED {
                    wrong(7);
                }
            }
            wrong(0);
        }
        let mut how = 0;
        unsafe { libc::waitpid(child, &mut how, 0) };
        assert!(libc::WIFEXITED(how), "it was ended: {how}");
        assert_eq!(libc::WEXITSTATUS(how), 0);
    }
}
