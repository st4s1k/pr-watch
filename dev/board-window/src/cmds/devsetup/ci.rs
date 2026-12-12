use super::Setup;
use crate::github::Github;
use crate::which::Which;
use lazy_regex::regex;
use reqwest::Method;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const COPY: &str = "st4s1k/pr-watch";
const HOST: &str = "github.com";
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct CiRunners;

impl CiRunners {
    fn token(gh: &Github) -> Option<String> {
        let out = gh
            .write(
                HOST,
                Method::POST,
                &format!("repos/{COPY}/actions/runners/registration-token"),
                None,
                TIMEOUT,
            )
            .ok()?;
        let body: Value = serde_json::from_str(&out).ok()?;
        body["token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(String::from)
    }

    fn shown(cmd: &mut Command) -> bool {
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    fn install_macos(gh: &Github, dir: &Path, token: &str, host: &str) -> bool {
        let _ = fs::create_dir_all(dir);
        let Ok(out) = gh.get(HOST, "repos/actions/runner/releases/latest", TIMEOUT) else {
            return false;
        };
        let Ok(release) = serde_json::from_str::<Value>(&out) else {
            return false;
        };
        let matcher = regex!(r"osx-arm64-[0-9.]+tar[.]gz$");
        let Some(url) = release["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|asset| asset["browser_download_url"].as_str())
            .find(|u| matcher.is_match(u))
            .map(String::from)
        else {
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
        let gh = Github::new();
        if !gh.signed_in(HOST) {
            s.say("GitHub: not signed in to github.com");
            s.need("add a GitHub token for github.com in PR Watch (Settings › GitHub)");
            return;
        }
        let permissions = format!("repos/{COPY}/actions/permissions");
        let payload = json!({"enabled": true, "allowed_actions": "all"});
        if gh
            .write(HOST, Method::PUT, &permissions, Some(&payload), TIMEOUT)
            .is_ok()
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
        } else if let Some(token) = Self::token(&gh) {
            if Self::install_macos(&gh, &dir, &token, &host) {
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
            s.need(
                "refresh the github.com token in PR Watch (Settings › GitHub) with the repo scope",
            );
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
        } else if let Some(token) = Self::token(&gh) {
            if Self::run_linux(&token) {
                s.say("Linux runner: started in Docker (prw-linux-runner)");
            } else {
                s.say("Linux runner: failed");
                s.need("prw-dev run setup ci");
            }
        } else {
            s.say("Linux runner: no registration token");
            s.need(
                "refresh the github.com token in PR Watch (Settings › GitHub) with the repo scope",
            );
        }
    }
}
