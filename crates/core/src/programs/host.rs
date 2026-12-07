use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::process::{self, Failed};
use crate::programs::{Programs, SignatureFault};
use crate::ProgramsError;
use prw_types::computer::Computer;

const LOOK: Duration = Duration::from_secs(15);
const INSTALL: Duration = Duration::from_mins(15);
const EXIT: &str = "prw-exit:";
const TMUX_SERVER: &str = "pr-watch";
const TMUX_LIMIT: Duration = Duration::from_secs(30);
const LAUNCHCTL_LIMIT: Duration = Duration::from_secs(90);
const DOCKER_LIMIT: Duration = Duration::from_secs(20);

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

    fn tmux(&self, args: &[String]) -> Result<String, Failed> {
        let tmux = find("tmux").ok_or_else(|| Failed::Said("tmux is not installed".into()))?;
        let mut command = Command::new(tmux);
        command.args(["-L", TMUX_SERVER]).args(args);
        process::run(command, "tmux", TMUX_LIMIT).map(|reply| reply.out)
    }

    fn launchctl_bootout(&self, target: &str) -> Result<(), Failed> {
        let Some(launchctl) = find("launchctl") else {
            return Ok(());
        };
        let mut command = Command::new(launchctl);
        command.args(["bootout", target]);
        process::run(command, "launchctl", LAUNCHCTL_LIMIT).map(drop)
    }

    fn gh_login(&self, host: &str) -> io::Result<Child> {
        let gh = find("gh").ok_or(io::ErrorKind::NotFound)?;
        Command::new(gh)
            .args([
                "auth",
                "login",
                "--hostname",
                host,
                "--web",
                "--git-protocol",
                "https",
                "--scopes",
                "repo,read:org",
            ])
            .env("GH_HOST", host)
            .env("GH_PROMPT_DISABLED", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    fn spawn_piped(
        &self,
        program: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> io::Result<Child> {
        let bin = find(program).ok_or(io::ErrorKind::NotFound)?;
        let mut command = Command::new(bin);
        if program == "claude" {
            crate::session::env::quiet(&mut command);
        }
        command
            .args(args)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    fn docker_prune(&self, env: &[(String, String)]) -> Result<String, Failed> {
        let mut command = Command::new("docker");
        command
            .args(["image", "prune", "-f"])
            .envs(env.iter().map(|(name, value)| (name, value)));
        process::run(command, "docker", DOCKER_LIMIT).map(|reply| reply.out)
    }

    fn prw(&self, args: &[String]) -> io::Result<Child> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0208);
        command.spawn()
    }

    fn ps(&self, args: &[String]) -> Result<String, Failed> {
        let mut command = Command::new("ps");
        command.args(args);
        process::run(command, "ps", LOOK).map(|reply| reply.out)
    }
}

impl HostPrograms {
    pub fn spawn_serve(
        program: &Path,
        checkout_app: Option<(&str, &Path)>,
        path: &str,
        cwd: &Path,
        log: &Path,
    ) -> io::Result<Child> {
        let out = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)?;
        let err = out.try_clone()?;
        let mut command = Command::new(program);
        command
            .args(["serve", "--app"])
            .env("PATH", path)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err));
        if let Some((key, app)) = checkout_app {
            command.env(key, app);
        }
        command.spawn()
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
        "agy" => "https://antigravity.google/docs/cli",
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
