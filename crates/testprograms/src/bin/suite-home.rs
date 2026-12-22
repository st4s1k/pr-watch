use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use testprograms::{AccountHome, RunHome, Running};

fn run() -> std::io::Result<()> {
    let own = std::process::id();
    let owner = Running::read()
        .and_then(|all| all.ancestors(own).first().copied())
        .unwrap_or(own);
    let home = RunHome::make(&RunHome::root(), owner)?;
    let real = AccountHome::path();
    let pairs = home.env(
        real.as_deref(),
        env::var_os("CARGO_HOME"),
        env::var_os("RUSTUP_HOME"),
    );
    let Some(env_file) = env::var_os("NEXTEST_ENV") else {
        return Err(std::io::Error::other(
            "NEXTEST_ENV is not set: run it as a nextest setup script",
        ));
    };
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(env_file)?;
    for (name, value) in pairs {
        writeln!(file, "{name}={}", value.to_string_lossy())?;
    }
    println!("home for this run: {}", home.dir().display());
    Ok(())
}

fn main() {
    if let Err(why) = run() {
        eprintln!("suite-home: {why}");
        std::process::exit(1);
    }
}
