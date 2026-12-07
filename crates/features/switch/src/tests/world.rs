use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prw_core::git::MockGit;
use prw_core::programs::MockPrograms;
use prw_store::memory::Memory;
use prw_store::store;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub programs: MockPrograms,
    pub git: MockGit,
    _one: MutexGuard<'static, ()>,
}

impl World {
    pub fn new(name: &str) -> World {
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = std::env::temp_dir().join(format!("prw-switch-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for inside in ["state", "home/.claude", "release"] {
            fs::create_dir_all(folder.join(inside)).expect("a folder");
        }
        std::env::set_var("HOME", folder.join("home"));
        std::env::set_var("CLAUDE_CONFIG_DIR", folder.join("home/.claude"));
        std::env::set_var("PRW_RELEASE_DIR", folder.join("release"));
        World {
            state_dir: StateDir::new(folder.join("state")),
            folder,
            programs: MockPrograms::new(),
            git: MockGit::new(),
            _one: one,
        }
    }

    pub fn old_app(&self) {
        fs::write(self.state_dir.join("actions.log"), "ran\n").expect("the old log");
    }

    pub fn launch_agent(&self) -> PathBuf {
        let plist = self
            .folder
            .join("home/Library/LaunchAgents/local.pr-watch.plist");
        fs::create_dir_all(plist.parent().expect("a parent")).expect("LaunchAgents");
        fs::write(&plist, "<plist/>\n").expect("a plist");
        plist
    }

    pub fn target() -> String {
        format!("gui/{}/local.pr-watch", Computer::user_id())
    }

    pub fn tmux(&mut self, screens: &'static [(&'static str, &'static str)], kills: usize) {
        self.programs
            .expect_tmux()
            .withf(|args| args[0] == "list-sessions")
            .returning(move |_| {
                let names: Vec<&str> = screens.iter().map(|(name, _)| *name).collect();
                Ok(names.join("\n"))
            });
        self.programs
            .expect_tmux()
            .withf(|args| args[0] == "capture-pane")
            .returning(move |args| {
                Ok(screens
                    .iter()
                    .find(|(name, _)| args[3] == format!("={name}:"))
                    .map_or_else(String::new, |(_, screen)| (*screen).to_string()))
            });
        self.programs
            .expect_tmux()
            .withf(|args| args == ["kill-server"])
            .times(kills)
            .returning(|_| Ok(String::new()));
    }

    pub fn memory(&self, key: &str) -> Option<String> {
        let conn = store::open(&self.state_dir.db()).expect("the database");
        Memory::on(&conn).get(key).expect("a read")
    }

    pub fn remember(&self, key: &str, value: &str) {
        let conn = store::open(&self.state_dir.db()).expect("the database");
        Memory::on(&conn).set(key, value, 0).expect("a write");
    }
}
