use crate::cmds::devhome::DevHome;
use std::fs::{self, OpenOptions};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::IoAt;
use crate::Error;

pub struct Relaunch;

impl Relaunch {
    pub fn program(krate: &Path, apps: &Path) -> PathBuf {
        let own = krate.join("target/release/prw-dev");
        let app = apps.join("PR Watch (Devboard).app/Contents/MacOS/prw-dev");
        if fs::read_link(&app).is_ok_and(|to| to == own) {
            app
        } else {
            own
        }
    }

    pub fn last_error(said: &str) -> String {
        let lines: Vec<&str> = said
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        lines
            .iter()
            .rev()
            .find(|l| l.starts_with("error"))
            .or(lines.last())
            .map_or("the build failed".into(), |l| (*l).to_string())
    }

    pub fn restart_with(
        tools: &Path,
        place: Option<&str>,
        build: impl FnOnce() -> Result<(), Error>,
        start: impl FnOnce(&Path, &[String]) -> Result<(), Error>,
    ) -> Result<String, Error> {
        build().map_err(|said| Error::Failed(Self::last_error(&said.to_string())))?;
        fs::create_dir_all(DevHome::of(tools).join("state"))?;
        let program = Self::program(&tools.join("board-window"), Path::new("/Applications"));
        start(
            &program,
            &[
                tools.display().to_string(),
                place.unwrap_or("restart").to_string(),
            ],
        )?;
        Ok("restarted".into())
    }

    pub fn build(tools: &Path) -> Result<(), Error> {
        let manifest = tools.join("board-window/Cargo.toml");
        let out = Command::new(crate::program::Program::cargo())
            .args(["build", "--release", "--manifest-path"])
            .arg(manifest)
            .current_dir(tools)
            .output()?;
        if out.status.success() {
            Ok(())
        } else {
            Err(Error::Failed(
                String::from_utf8_lossy(&out.stderr).to_string(),
            ))
        }
    }

    fn start(tools: &Path, program: &Path, argv: &[String]) -> Result<(), Error> {
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(DevHome::of(tools).join("state/prw-dev.log"))?;
        let err = log.try_clone()?;
        Command::new(program)
            .args(argv)
            .current_dir(tools)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(err)
            .process_group(0)
            .spawn()
            .map(|_| ())
            .at(program.display().to_string())
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        if args.first().map(String::as_str) != Some("restart") {
            return match crate::bundle::Bundle::main(&["open".to_string()]) {
                0 => Ok(String::new()),
                _ => Err(Error::Failed("could not open the devboard".into())),
            };
        }
        Self::restart_with(
            tools,
            args.get(1).map(String::as_str),
            || Self::build(tools),
            |program, argv| Self::start(tools, program, argv),
        )
    }
}
