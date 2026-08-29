use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

static PIPE_WR: AtomicI32 = AtomicI32::new(-1);
pub static GOT_CHLD: AtomicBool = AtomicBool::new(false);

extern "C" fn sigchld_handler(_: libc::c_int) {
    let fd = PIPE_WR.load(Ordering::Relaxed);
    if fd >= 0 {
        let buf = [1u8];
        let _ = unsafe { libc::write(fd, buf.as_ptr() as *const libc::c_void, buf.len()) };
    }
    GOT_CHLD.store(true, Ordering::Relaxed);
}

pub fn setup_signals() -> i32 {
    let mut fds = [0i32; 2];
    let rc = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };

    if rc != 0 {
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return -1;
        }

        for &fd in &fds {
            unsafe {
                let fl = libc::fcntl(fd, libc::F_GETFL);
                if fl >= 0 {
                    libc::fcntl(fd, libc::F_SETFL, fl | libc::O_NONBLOCK);
                }

                let fdfl = libc::fcntl(fd, libc::F_GETFD);
                if fdfl >= 0 {
                    libc::fcntl(fd, libc::F_SETFD, fdfl | libc::FD_CLOEXEC);
                }
            }
        }
    }

    PIPE_WR.store(fds[1], Ordering::Relaxed);

    let handler = SigHandler::Handler(sigchld_handler);
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGCHLD);
    let action = SigAction::new(handler, SaFlags::SA_RESTART, mask);

    unsafe {
        let _ = sigaction(Signal::SIGCHLD, &action);
        libc::signal(libc::SIGTTOU, libc::SIG_IGN);
        libc::signal(libc::SIGTTIN, libc::SIG_IGN);
        libc::signal(libc::SIGTSTP, libc::SIG_IGN);
    }

    fds[0]
}

pub fn drain_signal_pipe(fd: i32) {
    if fd < 0 {
        return;
    }

    let mut buf = [0u8; 64];

    loop {
        let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };

        if n <= 0 {
            break;
        }
    }
}
