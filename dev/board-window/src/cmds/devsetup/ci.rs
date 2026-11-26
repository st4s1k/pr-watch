use super::Setup;
use crate::which::Which;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const COPY: &str = "st4s1k/pr-watch";
const HOST: &str = "github.com";

pub struct CiRunners;

impl CiRunners {
    fn token() -> Option<String> {
        Setup::gh(
            HOST,
            &[
                "api",
                "-X",
                "POST",
                &format!("repos/{COPY}/actions/runners/registration-token"),
                "--jq",
                ".token",
            ],
        )
        .filter(|t| !t.is_empty())
    }

    fn shown(cmd: &mut Command) -> bool {
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    fn install_macos(dir: &Path, token: &str, host: &str) -> bool {
        let _ = fs::create_dir_all(dir);
        let select =
            r#".assets[].browser_download_url | select(test("osx-arm64-[0-9.]+tar[.]gz$"))"#;
        let Some(url) = Setup::gh(
            HOST,
            &[
                "api",
                "repos/actions/runner/releases/latest",
                "--jq",
                select,
            ],
        )
        .and_then(|u| u.lines().next().map(String::from)) else {
            return false;
        };
        let step = |program: &str, args: &[&str]| {
            Self::shown(Command::new(program).current_dir(dir).args(args))
        };
        let name = format!("{host}-macos");
        Self::shown(Command::new("bash").current_dir(dir).args([
            "-c",
            r#"curl -sSfL "$0" | tar xz"#,
            &url,
        ])) && step(
            "./config.sh",
            &[
                "--unattended",
                "--url",
                &format!("https://github.com/{COPY}"),
                "--token",
                token,
                "--labels",
                "macOS",
                "--name",
                &name,
            ],
        ) && step("./svc.sh", &["install"])
            && step("./svc.sh", &["start"])
    }

    fn run_linux(token: &str) -> bool {
        let url = format!("REPO_URL=https://github.com/{COPY}");
        let token = format!("RUNNER_TOKEN={token}");
        let args = [
            "run",
            "-d",
            "--restart",
            "unless-stopped",
            "--name",
            "prw-linux-runner",
            "-e",
            &url,
            "-e",
            &token,
            "-e",
            "RUNNER_SCOPE=repo",
            "-e",
            "LABELS=linux",
            "-e",
            "DISABLE_AUTOMATIC_DEREGISTRATION=true",
            "-e",
            "CONFIGURED_ACTIONS_RUNNER_FILES_DIR=/runner/data",
            "-v",
            "prw-linux-runner:/runner/data",
            "myoung34/github-runner:latest",
        ];
        Command::new("docker")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    pub fn ensure(s: &mut Setup) {
        println!("Runners for the three systems");
        let dir = Setup::home().join("actions-runner-prw");
        let logged_in = Which::on_path("gh").is_some()
            && Setup::quiet(
                Command::new("gh")
                    .env("GH_HOST", HOST)
                    .args(["auth", "status"]),
            );
        if !logged_in {
            s.say("gh: not logged in to github.com");
            s.need("gh auth login --hostname github.com");
            return;
        }
        let permissions = format!("repos/{COPY}/actions/permissions");
        if Setup::gh(
            HOST,
            &[
                "api",
                "-X",
                "PUT",
                &permissions,
                "-F",
                "enabled=true",
                "-f",
                "allowed_actions=all",
            ],
        )
        .is_some()
        {
            s.say(format!("Actions: on for {COPY}"));
        } else {
            s.say(format!("Actions: could not be turned on for {COPY}"));
            s.need(format!("turn Actions on in {COPY}'s settings"));
            return;
        }
        let host = Setup::output(Command::new("hostname").arg("-s")).unwrap_or_default();
        if Setup::executable(&dir.join("svc.sh")) {
            s.say(format!("macOS runner: there ({})", dir.display()));
        } else if let Some(token) = Self::token() {
            if Self::install_macos(&dir, &token, &host) {
                s.say(format!(
                    "macOS runner: installed as a service in {}",
                    dir.display()
                ));
            } else {
                s.say("macOS runner: failed");
                s.need("prw-dev run setup ci");
            }
        } else {
            s.say("macOS runner: no registration token");
            s.need("gh auth refresh -h github.com -s repo");
        }
        if Which::on_path("docker").is_none() {
            s.say("Linux runner: Docker not installed");
            s.need("install Docker Desktop, then prw-dev run setup ci");
        } else if Setup::quiet(Command::new("docker").args([
            "container",
            "inspect",
            "prw-linux-runner",
        ])) {
            s.say("Linux runner: there (prw-linux-runner)");
        } else if let Some(token) = Self::token() {
            if Self::run_linux(&token) {
                s.say("Linux runner: started in Docker (prw-linux-runner)");
            } else {
                s.say("Linux runner: failed");
                s.need("prw-dev run setup ci");
            }
        } else {
            s.say("Linux runner: no registration token");
            s.need("gh auth refresh -h github.com -s repo");
        }
    }
}
