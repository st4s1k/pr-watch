use crate::buildsdisk::BuildsDisk;
use crate::loadmeter;
use crate::memory::Memory;
use crate::procs::Procs;
use crate::space::Space;
use crate::theme::{AMBER, TEXT2};
use eframe::egui::Color32;
use std::process::Command;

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
    pub fn now() -> Texts {
        let builds = BuildsDisk::here();
        Texts {
            ps: Self::run("ps", &["-Ao", "pid,pcpu,rss,ucomm,args"]),
            vm_stat: Self::run("vm_stat", &[]),
            sysctl: Self::run(
                "sysctl",
                &[
                    "hw.memsize",
                    "vm.swapusage",
                    "kern.memorystatus_vm_pressure_level",
                ],
            ),
            df_main: Self::run("df", &["-k", "/"]),
            df_builds: builds
                .mounted()
                .then(|| Self::run("df", &["-k", &builds.mount().to_string_lossy()])),
        }
    }

    fn run(program: &str, args: &[&str]) -> String {
        let out = Command::new(program).args(args).env("LC_ALL", "C").output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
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

impl Reading {
    pub fn parse(load: [f32; 3], cores: usize, limit: f32, texts: &Texts) -> Reading {
        Reading {
            load,
            cores,
            limit,
            procs: Procs::parse(&texts.ps),
            memory: Memory::parse(&texts.vm_stat, &texts.sysctl),
            main: Space::parse(&texts.df_main),
            builds: texts.df_builds.as_deref().and_then(Space::parse),
        }
    }

    pub fn now() -> Reading {
        let mut avg = [0f64; 3];
        unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let limit = loadmeter::limit_from(&loadmeter::config(), cores);
        Self::parse(avg.map(|n| n as f32), cores, limit, &Texts::now())
    }

    pub fn cpu_of_all(&self) -> f32 {
        self.procs.cpu() / self.cores.max(1) as f32
    }

    pub fn fseventsd(&self) -> u64 {
        self.procs.rss_of(FSEVENTSD)
    }

    pub fn fseventsd_colour(&self) -> Color32 {
        if self.fseventsd() > FSEVENTSD_AMBER {
            AMBER
        } else {
            TEXT2
        }
    }
}
