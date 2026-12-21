use anyhow::Result;
use prw_dev::testhome::TestHome;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn run() -> Result<()> {
    let out_dir = std::env::args_os()
        .nth(1)
        .map_or_else(std::env::temp_dir, PathBuf::from);
    let pairs = TestHome::pairs(&out_dir)?;
    for (name, value) in pairs
        .iter()
        .filter(|(name, _)| name.starts_with("GIT_CONFIG"))
    {
        std::env::set_var(name, value);
    }
    let path = prw_dev::dayfixture::DayFixture::write_day(&out_dir)?;
    if let Some(env_file) = std::env::var_os("NEXTEST_ENV") {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(env_file)?;
        writeln!(file, "PRW_DAY_FIXTURE={}", path.display())?;
        for (name, value) in pairs {
            writeln!(file, "{name}={value}")?;
        }
    }
    Ok(())
}

fn main() {
    if let Err(why) = run() {
        eprintln!("dev-day-fixture: {why:#}");
        std::process::exit(1);
    }
}
