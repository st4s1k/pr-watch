use crate::loadreading::GB;
use crate::memory::Memory;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(60);
const TICK: Duration = Duration::from_millis(500);

pub struct RamPeak {
    over: Arc<AtomicBool>,
    peak: Arc<AtomicU64>,
    sampler: JoinHandle<()>,
}

impl RamPeak {
    pub fn start() -> RamPeak {
        let (over, peak) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        );
        let (stop, seen) = (Arc::clone(&over), Arc::clone(&peak));
        let sampler = std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if let Some(now) = Memory::read_with(prw_types::computer::Computer::command_output)
                {
                    seen.fetch_max(now.used, Ordering::Relaxed);
                }
                let mut waited = Duration::ZERO;
                while waited < LOOK && !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(TICK);
                    waited += TICK;
                }
            }
        });
        RamPeak {
            over,
            peak,
            sampler,
        }
    }

    pub fn finish(self) -> u64 {
        self.over.store(true, Ordering::Relaxed);
        let _ = self.sampler.join();
        if let Some(now) = Memory::read_with(prw_types::computer::Computer::command_output) {
            self.peak.fetch_max(now.used, Ordering::Relaxed);
        }
        self.peak.load(Ordering::Relaxed)
    }

    pub fn words(bytes: &str) -> String {
        bytes
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|bytes| *bytes > 0)
            .map_or(String::new(), |bytes| {
                let tenths = (bytes * 10 + GB / 2) / GB;
                format!(" · RAM peak {}.{} GB", tenths / 10, tenths % 10)
            })
    }
}
