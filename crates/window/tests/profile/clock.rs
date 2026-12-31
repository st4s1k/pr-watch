#![allow(unsafe_code)]
use std::time::Duration;

#[cfg(unix)]
pub struct FrameClock(Duration);

#[cfg(unix)]
impl FrameClock {
    pub fn start() -> Self {
        FrameClock(Self::now())
    }

    pub fn elapsed(&self) -> Duration {
        Self::now().saturating_sub(self.0)
    }

    fn now() -> Duration {
        let mut at = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let read = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut at) };
        assert_eq!(read, 0, "the thread's CPU clock reads");
        Duration::new(
            at.tv_sec.cast_unsigned(),
            u32::try_from(at.tv_nsec).unwrap_or_default(),
        )
    }
}

#[cfg(not(unix))]
pub struct FrameClock(std::time::Instant);

#[cfg(not(unix))]
impl FrameClock {
    pub fn start() -> Self {
        FrameClock(std::time::Instant::now())
    }

    pub fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}
