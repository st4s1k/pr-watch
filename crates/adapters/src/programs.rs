use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use portable_pty::{native_pty_system, PtySize};
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::Cli;
use prw_core::process::{self, Failed};
use prw_core::programs::{find, Fix, Programs, SignatureFault, SpawnedPty};
use prw_core::session::Tool;
use prw_core::ProgramsError;
use prw_processes::Processes;
use prw_types::statedir::StateDir;

use crate::session::ptycommand::PtyCommand;
use crate::session::ptyread::PtyRead;
use crate::session::ptywrite::PtyWrite;
use crate::session::TermScreenReader;
use crate::testenv::TestEnv;
use prw_core::processgroup::ProcessGroup;
use prw_core::processlist::ProcessList;
use prw_core::processtree::ProcessTree;

const LOOK: Duration = Duration::from_secs(15);
const INSTALL: Duration = Duration::from_mins(15);
const DOCKER_LIMIT: Duration = Duration::from_secs(20);
const CODESIGN: &str = "/usr/bin/codesign";
const CODESIGN_LIMIT: Duration = Duration::from_secs(10);
const SCUTIL_LIMIT: Duration = Duration::from_secs(10);

fn codesign_override() -> Option<String> {
    TestEnv::var("PRW_CODESIGN_COMMAND").filter(|program| !program.is_empty())
}

fn verify_signature_with(program: &str, app: &Path, limit: Duration) -> Result<(), SignatureFault> {
    let mut command = Command::new(program);
    command.args(["--verify", "--deep", "--strict"]).arg(app);
    let raw = process::run_raw(command, "codesign", limit).map_err(|why| match why {
        Failed::TimedOut => SignatureFault::NotRun(format!("codesign {}", process::STOPPED)),
        Failed::Halted(said) | Failed::Reach { why: said, .. } | Failed::Said(said) => {
            SignatureFault::NotRun(said)
        }
    })?;
    if raw.code == 0 {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&raw.stderr);
    Err(SignatureFault::Unverified(
        said.lines().next().map(str::to_string),
    ))
}

fn team_of_with(program: &str, app: &Path, limit: Duration) -> Option<String> {
    let mut command = Command::new(program);
    command.arg("-dv").arg(app);
    let shown = process::run_raw(command, "codesign", limit).ok()?;
    String::from_utf8_lossy(&shown.stderr)
        .lines()
        .find_map(|line| line.strip_prefix("TeamIdentifier=").map(str::to_string))
        .filter(|team| team != "not set")
}

fn mac_name_with(
    system: prw_types::System,
    program: &str,
    hostname_file: &Path,
    hostname_env: Option<String>,
    computer_env: Option<String>,
    limit: Duration,
) -> String {
    let nonempty = |text: String| {
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    };
    if system == prw_types::System::Mac {
        let mut command = Command::new(program);
        command.args(["--get", "ComputerName"]);
        if let Some(name) = process::run(command, "scutil", limit)
            .ok()
            .and_then(|reply| nonempty(reply.out))
        {
            return name;
        }
    }
    if let Some(name) = computer_env.and_then(nonempty) {
        return name;
    }
    if system == prw_types::System::Linux {
        if let Some(name) = std::fs::read_to_string(hostname_file)
            .ok()
            .and_then(nonempty)
        {
            return name;
        }
        if let Some(name) = hostname_env.and_then(nonempty) {
            return name;
        }
    }
    system.this_computer().to_string()
}

pub struct HostPrograms;

impl HostPrograms {
    pub fn windows_check_args(command: &str) -> Vec<String> {
        vec!["/C".to_string(), format!("( {command} ) 2>&1")]
    }
}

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
        if let Some(program) = codesign_override() {
            return verify_signature_with(&program, app, CODESIGN_LIMIT);
        }
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        verify_signature_with(CODESIGN, app, CODESIGN_LIMIT)
    }

    fn team_of(&self, app: &Path) -> Option<String> {
        if let Some(program) = codesign_override() {
            return team_of_with(&program, app, CODESIGN_LIMIT);
        }
        if !cfg!(target_os = "macos") {
            return None;
        }
        team_of_with(CODESIGN, app, CODESIGN_LIMIT)
    }

    fn run_check(
        &self,
        dir: &Path,
        command: &str,
        limit: Duration,
    ) -> Result<(bool, String), Failed> {
        #[cfg(windows)]
        let run = {
            let mut cmd = Command::new("cmd");
            cmd.current_dir(dir).args(Self::windows_check_args(command));
            cmd
        };
        #[cfg(not(windows))]
        let run = {
            let mut cmd = Command::new("/bin/sh");
            cmd.current_dir(dir)
                .args(["-c", &format!("( {command}\n) 2>&1")]);
            cmd
        };
        let raw = process::run_raw(run, "the check", limit)?;
        let mut said = String::from_utf8_lossy(&raw.stdout).into_owned();
        if !raw.stderr.is_empty() {
            said.push_str(&String::from_utf8_lossy(&raw.stderr));
        }
        Ok((raw.code == 0, said))
    }

    fn mac_name(&self) -> String {
        mac_name_with(
            prw_types::System::current(),
            "/usr/sbin/scutil",
            Path::new("/etc/hostname"),
            std::env::var("HOSTNAME").ok(),
            std::env::var("COMPUTERNAME").ok(),
            SCUTIL_LIMIT,
        )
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
            prw_core::session::env::quiet(&mut command);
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
        let docker =
            find("docker").ok_or_else(|| Failed::Said("docker is not installed".into()))?;
        let mut command = Command::new(docker);
        command
            .args(["image", "prune", "-f"])
            .envs(env.iter().map(|(name, value)| (name, value)));
        process::run(command, "docker", DOCKER_LIMIT).map(|reply| reply.out)
    }

    fn prw(&self, tool: Tool, args: &[String]) -> io::Result<Child> {
        let bin = match prw_core::session::start::tool(tool) {
            Ok(path) if path.is_file() => path,
            _ => std::env::current_exe()?,
        };
        let mut command = Command::new(bin);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0208);
        crate::handles::Handles::uninherit_std();
        command.spawn()
    }

    fn ps(&self, args: &[String]) -> Result<String, Failed> {
        let mut command = Command::new("ps");
        command.args(args);
        process::run(command, "ps", LOOK).map(|reply| reply.out)
    }

    fn processes(&self) -> Result<Processes, Failed> {
        ProcessList::read()
    }

    fn spawn_pty(
        &self,
        program: &str,
        args: &[String],
        cols: u16,
        rows: u16,
    ) -> io::Result<SpawnedPty> {
        let bin = find(program).ok_or(io::ErrorKind::NotFound)?;
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|why| io::Error::other(why.to_string()))?;
        let command = PtyCommand::build(&bin.to_string_lossy(), args, &[], false);
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|why| io::Error::other(why.to_string()))?;
        drop(pair.slave);
        let child_pid = child.process_id();
        let tree = child_pid.and_then(ProcessTree::attach).map(Arc::new);
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|why| io::Error::other(why.to_string()))?;
        let mut writer_io = pair
            .master
            .take_writer()
            .map_err(|why| io::Error::other(why.to_string()))?;
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(64);
        std::thread::spawn(move || {
            for bytes in rx {
                if writer_io
                    .write_all(&bytes)
                    .and_then(|()| writer_io.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let pty_screen = Box::new(TermScreenReader::new(
            PtyRead::new(reader, tx.clone()),
            cols,
            rows,
        ));
        let pty_writer = Box::new(PtyWrite::new(tx));
        let child_killer = Arc::new(Mutex::new(child.clone_killer()));
        let tree_kill = tree.as_ref().map(Arc::clone);
        let killer: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let mut child_killer = child_killer
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            ProcessGroup::stop(child_pid, tree_kill.as_deref(), || {
                if let Err(why) = child_killer.kill() {
                    tracing::debug!(%why, "could not kill program child");
                }
            });
        });
        let child_try = Arc::new(Mutex::new(child));
        let child_wait = Arc::clone(&child_try);
        let try_wait = Box::new(move || {
            let mut guard = child_try
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard
                .try_wait()
                .map(|opt| opt.map(|status| status.success()))
        });
        let wait = Box::new(move || {
            let mut guard = child_wait
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.wait().map(|status| status.success())
        });
        let master = pair.master;
        let close = Box::new(move || {
            drop(master);
            ProcessTree::terminate(tree.as_deref());
        });
        Ok(SpawnedPty::new(
            pty_screen, pty_writer, killer, try_wait, wait, close,
        ))
    }

    fn sign_in(&self, cli: Cli, state: &StateDir) -> LoginStatus {
        cli.provider().login_status(state)
    }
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
        ("winget", "claude") => vec!["--id", "Anthropic.ClaudeCode", "-e"],
        ("winget", "docker") => vec!["--id", "Docker.DockerDesktop", "-e"],
        ("brew" | "apt-get" | "dnf" | "pacman", "git") => vec!["git"],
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
        Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
            Err(ProgramsError::Said(why))
        }
    }
}

#[cfg(test)]
#[path = "tests/programs.rs"]
mod tests;
