use crate::loadmeter;
use crate::memory::Memory;
use crate::procs::Procs;
use crate::space::Space;
use crate::theme::Palette;
use egui::Color32;
use num_traits::ToPrimitive;

pub const GB: u64 = 1024 * 1024 * 1024;
const FSEVENTSD: &str = "fseventsd";
const FSEVENTSD_AMBER: u64 = 2 * GB;

pub struct Texts {
    pub ps: String,
    pub vm_stat: String,
    pub sysctl: String,
    pub df_main: String,
    pub df_builds: Option<String>,
}

impl Texts {
    pub fn read_with(run: impl Fn(&str, &[&str]) -> String, df_builds: Option<String>) -> Texts {
        Texts {
            ps: run("ps", &["-Ao", "pid,pcpu,rss,ucomm,args"]),
            vm_stat: run("vm_stat", &[]),
            sysctl: run("sysctl", &Memory::SYSCTL),
            df_main: run("df", &["-k", "/"]),
            df_builds,
        }
    }
}

pub struct Reading {
    pub load: [f32; 3],
    pub cores: usize,
    pub limit: f32,
    pub procs: Procs,
    pub memory: Option<Memory>,
    pub main: Option<Space>,
    pub builds: Option<Space>,
}

#[cfg(unix)]
fn load_avg() -> [f32; 3] {
    let mut avg = [0f64; 3];
    unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
    avg.map(|n| n.to_f32().unwrap_or_default())
}

#[cfg(not(unix))]
fn load_avg() -> [f32; 3] {
    [0.0; 3]
}

impl Reading {
    pub fn parse(
        load: [f32; 3],
        cores: usize,
        limit: f32,
        texts: &Texts,
        is_provider: fn(&str) -> bool,
    ) -> Reading {
        Reading {
            load,
            cores,
            limit,
            procs: Procs::parse(&texts.ps, is_provider),
            memory: Memory::parse(&texts.vm_stat, &texts.sysctl),
            main: Space::parse(&texts.df_main),
            builds: texts.df_builds.as_deref().and_then(Space::parse),
        }
    }

    pub fn read_with(
        run: impl Fn(&str, &[&str]) -> String,
        df_builds: Option<String>,
        limit: Option<f32>,
        is_provider: fn(&str) -> bool,
    ) -> Reading {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let limit = loadmeter::limit_from(limit, cores);
        Self::parse(
            load_avg(),
            cores,
            limit,
            &Texts::read_with(run, df_builds),
            is_provider,
        )
    }

    pub fn cpu_of_all(&self) -> f32 {
        self.procs.cpu() / self.cores.max(1).to_f32().unwrap_or(1.0)
    }

    pub fn fseventsd(&self) -> u64 {
        self.procs.rss_of(FSEVENTSD)
    }

    pub fn fseventsd_colour(&self, t: &Palette) -> Color32 {
        if self.fseventsd() > FSEVENTSD_AMBER {
            t.amber
        } else {
            t.muted
        }
    }
}
