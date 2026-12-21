use crate::cmds::devhome::DevHome;
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

pub struct TestHome;

impl TestHome {
    pub const MARKER: &'static str = "PRW_DEV_UNDER_TEST";

    fn tool_dir(var: &str, home: &Path, sub: &str) -> PathBuf {
        if let Some(dir) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            return PathBuf::from(dir);
        }
        let from_home = home.join(sub);
        if from_home.exists() {
            return from_home;
        }
        DevHome::real_user_home()
            .map(|real| real.join(sub))
            .filter(|path| path.exists())
            .unwrap_or(from_home)
    }

    fn suite_home(out_dir: &Path) -> Result<(PathBuf, PathBuf)> {
        let tag = std::env::var("NEXTEST_RUN_ID")
            .ok()
            .filter(|id| !id.is_empty())
            .map_or_else(
                || std::process::id().to_string(),
                |id| id.chars().take(12).collect(),
            );
        crate::dayfixture::DayFixture::clean_stale(out_dir);
        let home = out_dir.join(format!("prw-dev-{tag}"));
        let dev = home.join(".pr-watch-dev");
        fs::create_dir_all(&dev)?;
        fs::write(
            home.join(".gitconfig"),
            "[user]\n\tname = Test\n\temail = test@example.com\n",
        )?;
        Ok((home, dev))
    }

    pub fn pairs(out_dir: &Path) -> Result<Vec<(&'static str, String)>> {
        let base_home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let cargo_home = Self::tool_dir("CARGO_HOME", &base_home, ".cargo");
        let rustup_home = Self::tool_dir("RUSTUP_HOME", &base_home, ".rustup");
        let (home, dev) = Self::suite_home(out_dir)?;
        Ok(vec![
            ("CARGO_HOME", cargo_home.display().to_string()),
            ("RUSTUP_HOME", rustup_home.display().to_string()),
            ("HOME", home.display().to_string()),
            (
                "GIT_CONFIG_GLOBAL",
                home.join(".gitconfig").display().to_string(),
            ),
            ("GIT_CONFIG_NOSYSTEM", "1".to_string()),
            ("GIT_CONFIG_COUNT", "0".to_string()),
            ("GIT_CONFIG_PARAMETERS", String::new()),
            ("PR_WATCH_DEV_HOME", dev.display().to_string()),
            (crate::standing::ENV_FILE, String::new()),
            (Self::MARKER, "1".to_string()),
        ])
    }

    pub fn enter() {
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        if set(Self::MARKER) {
            return;
        }
        if set("NEXTEST_RUN_ID") {
            std::env::set_var(Self::MARKER, "1");
            return;
        }
        let pairs = Self::pairs(&std::env::temp_dir())
            .unwrap_or_else(|why| panic!("no temp home for the tests: {why:#}"));
        for (name, value) in pairs {
            std::env::set_var(name, value);
        }
    }
}
