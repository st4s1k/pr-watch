//! Measuring only: runs the real git (path in TT_SPLIT_REAL_GIT) with the same arguments and the same
//! stdin, stdout and stderr, and exits with git's code. After git ends it appends one line, in one write, to
//! the file in TT_SPLIT_LOG: subcommand, git's user and sys CPU (git and the programs git itself waited for),
//! the wall, this wrapper's own user and sys CPU.
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitCode};
use std::time::Instant;

fn seconds(time: libc::timeval) -> f64 {
    time.tv_sec as f64 + f64::from(time.tv_usec) / 1e6
}

fn usage(who: libc::c_int) -> (f64, f64) {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(who, &mut usage) };
    (seconds(usage.ru_utime), seconds(usage.ru_stime))
}

/// The first word that is not an option (`-C dir` and `-c key=value` take a word).
fn subcommand(args: &[String]) -> &str {
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => at += 2,
            word if word.starts_with('-') => at += 1,
            word => return word,
        }
    }
    "?"
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let real = std::env::var_os("TT_SPLIT_REAL_GIT").expect("TT_SPLIT_REAL_GIT");
    let start = Instant::now();
    let status = Command::new(real).args(&args).status();
    let wall = start.elapsed().as_secs_f64();
    let (user, sys) = usage(libc::RUSAGE_CHILDREN);
    let (own_user, own_sys) = usage(libc::RUSAGE_SELF);
    if let Some(log) = std::env::var_os("TT_SPLIT_LOG") {
        let line = format!(
            "{}\t{user:.6}\t{sys:.6}\t{wall:.6}\t{own_user:.6}\t{own_sys:.6}\n",
            subcommand(&args)
        );
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(line.as_bytes());
        }
    }
    match status {
        Ok(status) => ExitCode::from(
            status
                .code()
                .or_else(|| status.signal().map(|signal| 128 + signal))
                .unwrap_or(1) as u8,
        ),
        Err(_) => ExitCode::from(127),
    }
}
