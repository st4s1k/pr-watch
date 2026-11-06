// `prw-dev restart [x,y,w,h]`: the devboard's Restart to update. Builds first and starts the new window only after a
// good build, at the old window's place, though a window runs (the old one closes itself after the answer). Without the
// word `restart` the call opens the app (bundle.rs). `board-window` is the same call under an old window's name. Twin of
// runner/ts/tools/prw-dev.mjs.
use std::fs::{self, OpenOptions};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The program to start: the app's own (its link in the apps folder points at this crate's program), so a restart
/// started from the app stays the app in the Dock; else the crate's program
pub fn program(krate: &Path, apps: &Path) -> PathBuf {
    let own = krate.join("target/release/prw-dev");
    let app = apps.join("PR Watch (Devboard).app/Contents/MacOS/prw-dev");
    if fs::read_link(&app).is_ok_and(|to| to == own) { app } else { own }
}

/// The last error line of cargo's words: the last one that starts "error", else the last that says anything
pub fn last_error(said: &str) -> String {
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.iter().rev().find(|l| l.starts_with("error")).or(lines.last()).map_or("the build failed".into(), |l| (*l).to_string())
}

/// Builds with `build` (its error is cargo's words), then starts the program with `start` (given the program and its
/// arguments: the tools folder and the place, or the word "restart" for none, so the new window still waits for the old
/// one's lock). A failed build starts nothing
pub fn restart_with(
    tools: &Path,
    place: Option<&str>,
    build: impl FnOnce() -> Result<(), String>,
    start: impl FnOnce(&Path, &[String]) -> Result<(), String>,
) -> Result<String, String> {
    build().map_err(|said| last_error(&said))?;
    fs::create_dir_all(tools.join("state")).map_err(|e| e.to_string())?;
    let program = program(&tools.join("board-window"), Path::new("/Applications"));
    start(&program, &[tools.display().to_string(), place.unwrap_or("restart").to_string()])?;
    Ok("restarted".into())
}

/// cargo builds the crate; its words when it fails
pub fn build(tools: &Path) -> Result<(), String> {
    let cargo = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo/bin/cargo");
    let manifest = tools.join("board-window/Cargo.toml");
    let out = Command::new(cargo).args(["build", "--release", "--manifest-path"]).arg(manifest).current_dir(tools).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).to_string()) }
}

/// Starts the program apart from this one (its own process group), what it says going to state/prw-dev.log
fn start(tools: &Path, program: &Path, argv: &[String]) -> Result<(), String> {
    let log = OpenOptions::new().create(true).append(true).open(tools.join("state/prw-dev.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    Command::new(program).args(argv).current_dir(tools).stdin(Stdio::null()).stdout(log).stderr(err).process_group(0)
        .spawn().map(|_| ()).map_err(|e| format!("{}: {e}", program.display()))
}

pub fn run(tools: &Path, args: &[String]) -> Result<String, String> {
    if args.first().map(String::as_str) != Some("restart") {
        return match crate::bundle::main(&["open".to_string()]) {
            0 => Ok(String::new()),
            _ => Err("could not open the devboard".into()),
        };
    }
    restart_with(tools, args.get(1).map(String::as_str), || build(tools), |program, argv| start(tools, program, argv))
}
