use std::sync::atomic::{AtomicI32, Ordering};

static SEEN: AtomicI32 = AtomicI32::new(0);

const ENDING: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];

extern "C" fn noted(signal: libc::c_int) {
    SEEN.store(signal, Ordering::SeqCst);
}

pub struct Signals;

impl Signals {
    pub fn trap() {
        Self::route(noted as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }

    pub fn release() {
        Self::route(libc::SIG_DFL);
    }

    pub fn seen() -> i32 {
        SEEN.load(Ordering::SeqCst)
    }

    pub fn name(signal: i32) -> &'static str {
        match signal {
            libc::SIGTERM => "SIGTERM",
            libc::SIGINT => "SIGINT",
            libc::SIGHUP => "SIGHUP",
            _ => "a signal",
        }
    }

    fn route(handler: libc::sighandler_t) {
        for signal in ENDING {
            unsafe { libc::signal(signal, handler) };
        }
    }
}
