use anyhow::Result;
use prw_dev::cmds::devhome::DevHome;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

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
    let home = out_dir.join(format!("prw-dev-{tag}"));
    let dev = home.join(".pr-watch-dev");
    fs::create_dir_all(&dev)?;
    fs::write(
        home.join(".gitconfig"),
        "[user]\n\tname = Test\n\temail = test@example.com\n",
    )?;
    Ok((home, dev))
}

fn run() -> Result<()> {
    let out_dir = std::env::args_os()
        .nth(1)
        .map_or_else(std::env::temp_dir, PathBuf::from);
    let path = prw_dev::dayfixture::DayFixture::write_day(&out_dir)?;
    if let Some(env_file) = std::env::var_os("NEXTEST_ENV") {
        let base_home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let cargo_home = tool_dir("CARGO_HOME", &base_home, ".cargo");
        let rustup_home = tool_dir("RUSTUP_HOME", &base_home, ".rustup");
        let (home, dev) = suite_home(&out_dir)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(env_file)?;
        writeln!(file, "PRW_DAY_FIXTURE={}", path.display())?;
        writeln!(file, "CARGO_HOME={}", cargo_home.display())?;
        writeln!(file, "RUSTUP_HOME={}", rustup_home.display())?;
        writeln!(file, "HOME={}", home.display())?;
        writeln!(file, "PR_WATCH_DEV_HOME={}", dev.display())?;
        writeln!(file, "{}=", prw_dev::standing::ENV_FILE)?;
    }
    Ok(())
}

fn main() {
    if let Err(why) = run() {
        eprintln!("dev-day-fixture: {why:#}");
        std::process::exit(1);
    }
}
