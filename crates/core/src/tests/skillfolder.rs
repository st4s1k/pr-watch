use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prw_types::fresh_dir;
use prw_types::statedir::StateDir;

use crate::skillfolder::SkillFolder;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct Env {
    release: Option<OsString>,
    claude: Option<OsString>,
    _lock: MutexGuard<'static, ()>,
}

impl Env {
    fn set(release: &Path, claude: &Path) -> Self {
        let lock = ENV_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let env = Self {
            release: std::env::var_os("PRW_RELEASE_DIR"),
            claude: std::env::var_os("CLAUDE_CONFIG_DIR"),
            _lock: lock,
        };
        std::env::set_var("PRW_RELEASE_DIR", release);
        std::env::set_var("CLAUDE_CONFIG_DIR", claude);
        env
    }

    fn restore(name: &str, was: Option<&OsString>) {
        match was {
            Some(value) => std::env::set_var(name, value),
            None => std::env::remove_var(name),
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        Self::restore("PRW_RELEASE_DIR", self.release.as_ref());
        Self::restore("CLAUDE_CONFIG_DIR", self.claude.as_ref());
    }
}

fn skill_in(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("SKILL.md"), "---\nname: prw-pr-review\n---\n").unwrap();
}

#[test]
fn a_bundled_skill_is_found_when_no_copy_holds_it() {
    let root = fresh_dir("prw-skillfolder");
    let state = StateDir::new(root.join("state"));
    let (release, claude) = (root.join("release"), root.join("claude"));
    let _env = Env::set(&release, &claude);
    assert_eq!(SkillFolder::of(&state, "prw-pr-review"), None);

    let bundled = release.join("skills-prw/prw-pr-review");
    skill_in(&bundled);
    assert_eq!(SkillFolder::of(&state, "prw-pr-review"), Some(bundled));

    let yours = claude.join("skills/prw-pr-review");
    skill_in(&yours);
    assert_eq!(SkillFolder::of(&state, "prw-pr-review"), Some(yours));

    let edited = state.join("skills").join("prw-pr-review");
    skill_in(&edited);
    assert_eq!(SkillFolder::of(&state, "prw-pr-review"), Some(edited));
}
