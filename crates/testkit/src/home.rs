use std::path::{Path, PathBuf};

use prw_types::computer::Computer;
use testprograms::AccountHome;

pub struct RealHome;

impl RealHome {
    pub fn path() -> Option<PathBuf> {
        AccountHome::path()
    }

    pub fn refuse_as_home() {
        if let Some(home) = Computer::user_dir() {
            Self::refuse(&home);
        }
    }

    pub fn refuse(home: &Path) {
        let Some(real) = Self::path() else {
            return;
        };
        let same = home == real
            || matches!(
                (
                    prw_types::hostpath::HostPath::canonical(home),
                    prw_types::hostpath::HostPath::canonical(&real),
                ),
                (Ok(a), Ok(b)) if a == b
            );
        assert!(
            !same,
            "this test run has the real home {} as its HOME: run it by `cargo nextest run`, whose setup gives each run a home of its own",
            real.display()
        );
    }
}
