use crate::cmds::devhome::DevHome;
use crate::quota_read::QuotaRead;
use jiff::Timestamp;
use std::path::{Path, PathBuf};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(60);

pub struct QuotaBeat;

impl QuotaBeat {
    pub fn start(tools: &Path) {
        let tools = tools.to_path_buf();
        std::thread::spawn(move || loop {
            Self::tick(&tools);
            std::thread::sleep(EVERY);
        });
    }

    fn tick(tools: &Path) {
        let state = DevHome::of(tools).join("state");
        if !crate::session::masters::Masters::of(&state).any_agy() {
            return;
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let bin = crate::reader::agy::agy_program_in(&home);
        QuotaRead::beat(&state, &bin, Timestamp::now());
    }
}
