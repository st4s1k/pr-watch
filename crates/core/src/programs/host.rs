#![allow(clippy::disallowed_methods)]
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::computer::Computer;
use crate::process::{self, Failed};
use crate::programs::{Programs, SignatureFault};
use crate::ProgramsError;

const LOOK: Duration = Duration::from_secs(15);
const INSTALL: Duration = Duration::from_secs(900);
const EXIT: &str = "prw-exit:";

const PLACES: [&str; 6] = [
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/home/linuxbrew/.linuxbrew/bin",
    "C:\\Program Files\\GitHub CLI",
    "C:\\Program Files\\Git\\cmd",
    "C:\\Program Files\\Docker\\Docker\\resources\\bin",
];

pub struct Fix {
    pub command: Option<Vec<String>>,
    pub link: &'static str,
}

impl Fix {
    pub fn text(&self) -> String {
        self.command
            .as_ref()
            .map_or_else(|| self.link.to_string(), |command| command.join(" "))
    }
}

pub struct HostPrograms;

impl Programs for HostPrograms {
    fn find(&self, name: &str) -> Option<PathBuf> {
        find(name)
    }

    fn version(&self, program: &Path) -> String {
        version(program)
    }

    fn fix(&self, tool: &str) -> Fix {
        fix(tool)
    }

    fn install(&self, tool: &str) -> Result<String, ProgramsError> {
        install(tool)
    }

    fn verify_signature(&self, app: &Path) -> Result<(), SignatureFault> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        let mut command = Command::new("codesign");
        command.args(["--verify", "--deep", "--strict"]).arg(app);
        let out = command
            .output()
            .map_err(|why| SignatureFault::NotRun(why.to_string()))?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        Err(SignatureFault::Unverified(
            said.lines().next().map(str::to_string),
        ))
    }

    fn team_of(&self, app: &Path) -> Option<String> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let shown = Command::new("codesign").arg("-dv").arg(app).output().ok()?;
        String::from_utf8_lossy(&shown.stderr)
            .lines()
            .find_map(|line| line.strip_prefix("TeamIdentifier=").map(str::to_string))
            .filter(|team| team != "not set")
    }

    fn run_check(
        &self,
        dir: &Path,
        command: &str,
        limit: Duration,
    ) -> Result<(bool, String), Failed> {
        let mut run = Command::new("/bin/sh");
        run.current_dir(dir)
            .args(["-c", &format!("( {command}\n) 2>&1; echo \"{EXIT}$?\"")]);
        let reply = process::run(run, "the check", limit)?;
        let (said, code) = reply.out.trim_end().rsplit_once(EXIT).unwrap_or(("", "1"));
        Ok((code.trim() == "0", said.to_string()))
    }
}

pub fn find(name: &str) -> Option<PathBuf> {
    which::which(name).ok().or_else(|| {
        places()
            .into_iter()
            .map(|folder| folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
            .find(|place| place.is_file())
    })
}

fn places() -> Vec<PathBuf> {
    if let Some(given) = std::env::var_os("PRW_PLACES") {
        return std::env::split_paths(&given).collect();
    }
    let user = Computer::user_dir().map(|home| home.join(".local").join("bin"));
    PLACES.iter().map(PathBuf::from).chain(user).collect()
}

pub fn version(program: &Path) -> String {
    let mut command = Command::new(program);
    command.arg("--version");
    process::run(command, "version", LOOK)
        .ok()
        .and_then(|reply| reply.out.lines().next().map(|line| line.trim().to_string()))
        .unwrap_or_default()
}

fn link(tool: &str) -> &'static str {
    match tool {
        "git" => "https://git-scm.com/downloads",
        "gh" => "https://cli.github.com",
        "claude" => "https://docs.claude.com/en/docs/claude-code/setup",
        _ => "https://www.docker.com/get-started",
    }
}

fn package(installer: &str, tool: &str) -> Option<Vec<&'static str>> {
    let found = match (installer, tool) {
        ("brew", "claude") => vec!["--cask", "claude-code"],
        ("brew", "docker") => vec!["--cask", "docker"],
        ("winget", "git") => vec!["--id", "Git.Git", "-e"],
        ("winget", "gh") => vec!["--id", "GitHub.cli", "-e"],
        ("winget", "claude") => vec!["--id", "Anthropic.ClaudeCode", "-e"],
        ("winget", "docker") => vec!["--id", "Docker.DockerDesktop", "-e"],
        ("brew" | "apt-get" | "dnf" | "pacman", "git") => vec!["git"],
        ("brew" | "apt-get" | "dnf" | "pacman", "gh") => vec!["gh"],
        _ => return None,
    };
    Some(found)
}

fn installer() -> Option<(&'static str, PathBuf)> {
    let wanted: &[&str] = if cfg!(target_os = "macos") {
        &["brew"]
    } else if cfg!(windows) {
        &["winget"]
    } else {
        &["apt-get", "dnf", "pacman"]
    };
    wanted
        .iter()
        .find_map(|name| find(name).map(|program| (*name, program)))
}

fn install_words(installer: &str) -> &'static [&'static str] {
    match installer {
        "brew" => &["install"],
        "winget" => &[
            "install",
            "--accept-source-agreements",
            "--accept-package-agreements",
        ],
        "apt-get" | "dnf" => &["install", "-y"],
        _ => &["-S", "--noconfirm"],
    }
}

pub fn fix(tool: &str) -> Fix {
    let command = installer().and_then(|(name, program)| {
        let packages = package(name, tool)?;
        let mut command: Vec<String> = Vec::new();
        if !cfg!(windows) && !cfg!(target_os = "macos") {
            command.extend(["sudo".into(), "-n".into()]);
        }
        command.push(program.to_string_lossy().into_owned());
        command.extend(install_words(name).iter().map(ToString::to_string));
        command.extend(packages.iter().map(ToString::to_string));
        Some(command)
    });
    Fix {
        command,
        link: link(tool),
    }
}

pub fn install(tool: &str) -> Result<String, ProgramsError> {
    let fix = fix(tool);
    let Some(words) = &fix.command else {
        return Err(ProgramsError::NoInstaller(fix.link.to_string()));
    };
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]);
    match process::run(command, "the installer", INSTALL) {
        Ok(_) => Ok(format!("{tool} installed with: {}", fix.text())),
        Err(Failed::TimedOut) => Err(ProgramsError::InstallerTimedOut),
        Err(Failed::Said(why)) => Err(ProgramsError::Said(why)),
    }
}
