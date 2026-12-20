use std::time::Duration;

pub struct AwakeClock;

impl AwakeClock {
    pub fn from_100ns(ticks: u64) -> Duration {
        let secs = ticks / 10_000_000;
        let nanos = u32::try_from((ticks % 10_000_000) * 100).unwrap_or(0);
        Duration::new(secs, nanos)
    }

    #[cfg(windows)]
    pub fn now() -> Duration {
        let mut ticks: u64 = 0;
        let ok = unsafe {
            windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(
                &raw mut ticks,
            )
        };
        if ok != 0 {
            Self::from_100ns(ticks)
        } else {
            Duration::ZERO
        }
    }

    #[cfg(not(windows))]
    pub fn now() -> Duration {
        use std::sync::OnceLock;
        use std::time::Instant;

        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed()
    }
}
