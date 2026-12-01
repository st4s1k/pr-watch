use crate::loadreading::Texts;
use crate::whole::Whole;

const MB: f64 = 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pressure {
    Normal,
    Warning,
    Critical,
}

impl Pressure {
    pub fn of(level: u32) -> Pressure {
        match level {
            4.. => Pressure::Critical,
            2..=3 => Pressure::Warning,
            _ => Pressure::Normal,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Pressure::Normal => "normal",
            Pressure::Warning => "warning",
            Pressure::Critical => "critical",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub pressure: Pressure,
    pub swap_used: u64,
    pub swap_total: u64,
}

impl Memory {
    pub const SYSCTL: [&'static str; 3] = [
        "hw.memsize",
        "vm.swapusage",
        "kern.memorystatus_vm_pressure_level",
    ];

    pub fn parse(vm_stat: &str, sysctl: &str) -> Option<Memory> {
        let page = vm_stat
            .split("page size of ")
            .nth(1)?
            .split(' ')
            .next()?
            .parse::<u64>()
            .ok()?;
        let pages = |key: &str| {
            Self::value(vm_stat, key)?
                .trim_end_matches('.')
                .parse::<u64>()
                .ok()
        };
        let used = pages("Anonymous pages")?.saturating_sub(pages("Pages purgeable")?)
            + pages("Pages wired down")?
            + pages("Pages occupied by compressor")?;
        let total = Self::value(sysctl, "hw.memsize")?.parse().ok()?;
        let swap = Self::value(sysctl, "vm.swapusage").unwrap_or_default();
        let level =
            Self::value(sysctl, "kern.memorystatus_vm_pressure_level").and_then(|v| v.parse().ok());
        Some(Memory {
            total,
            used: used * page,
            pressure: Pressure::of(level.unwrap_or(1)),
            swap_used: Self::megabytes(swap, "used"),
            swap_total: Self::megabytes(swap, "total"),
        })
    }

    pub fn now() -> Option<Memory> {
        Self::parse(
            &Texts::run("vm_stat", &[]),
            &Texts::run("sysctl", &Self::SYSCTL),
        )
    }

    pub fn free(&self) -> u64 {
        self.total.saturating_sub(self.used)
    }

    fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
            .map(str::trim)
    }

    fn megabytes(swap: &str, key: &str) -> u64 {
        let from = swap
            .find(&format!("{key} = "))
            .map_or("", |i| &swap[i + key.len() + 3..]);
        let number = from.split('M').next().unwrap_or_default();
        Whole::unsigned(number.trim().parse::<f64>().unwrap_or(0.0) * MB)
    }
}
