use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::cmds::sonar::{Real, Up};
use crate::cmds::strings::Strings;
use crate::which::Which;
use lazy_regex::regex;
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::Cli;
use prw_types::statedir::StateDir;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Stdio};

pub const NEXTEST: &str = "0.9.150";
const SWEEP: &str = "0.8.0";
const MACHETE: &str = "0.10.1";
pub const SONAR_RUN: &str =
    "docker run -d --name sonarqube -p 127.0.0.1:9000:9000 sonarqube:community";

pub struct Machine;

impl Machine {
    pub fn rust(s: &mut Setup) {
        println!("Rust");
        let from_env = std::env::var_os("CARGO").map(std::path::PathBuf::from);
        let cargo = from_env
            .or_else(|| Which::on_path("cargo"))
            .unwrap_or_else(|| Setup::home().join(".cargo/bin/cargo"));
        if !Setup::executable(&cargo) {
            s.say("cargo: none");
            s.need("install rustup (docs/development/dev-tools.md, \"Continue on another Mac\"), then prw-dev run setup rust");
            return;
        }
        s.say("cargo: there");
        let bin = cargo
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        if Setup::output(Command::new(bin.join("cargo-nextest")).arg("--version"))
            .is_some_and(|v| v.contains(NEXTEST))
        {
            s.say(format!("nextest: {NEXTEST}"));
        } else {
            let url = format!("https://get.nexte.st/{NEXTEST}/mac");
            if Self::install_nextest(&url, &bin) {
                s.say(format!("nextest: {NEXTEST}, in {}", bin.display()));
            } else {
                s.say("nextest: not installed");
                s.need(format!(
                    "curl -LsSf {url} | tar zxf - -C {}",
                    Self::sh_quote(&bin)
                ));
            }
        }
        Self::pinned(s, &cargo, &bin, "cargo-sweep", SWEEP);
        Self::pinned(s, &cargo, &bin, "cargo-machete", MACHETE);
        if Setup::quiet(Command::new(bin.join("rustup")).args([
            "target",
            "add",
            "aarch64-apple-darwin",
            "x86_64-apple-darwin",
        ])) {
            s.say("targets: aarch64-apple-darwin and x86_64-apple-darwin");
        } else {
            s.say("targets: not added");
            s.need(format!(
                "{}/rustup target add aarch64-apple-darwin x86_64-apple-darwin",
                bin.display()
            ));
        }
    }

    fn install_nextest(url: &str, bin: &Path) -> bool {
        let Ok(mut fetch) = Command::new("curl")
            .args(["-LsSf", url])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let Some(body) = fetch.stdout.take() else {
            let _ = fetch.kill();
            let _ = fetch.wait();
            return false;
        };
        let unpack = Command::new("tar")
            .args(["zxf", "-", "-C"])
            .arg(bin)
            .stdin(Stdio::from(body))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let fetched = fetch.wait();
        fetched.is_ok_and(|st| st.success()) && unpack.is_ok_and(|st| st.success())
    }

    fn sh_quote(path: &Path) -> String {
        let text = path.display().to_string();
        format!("'{}'", text.replace('\'', "'\\''"))
    }

    fn pinned(
        s: &mut Setup,
        cargo: &std::path::Path,
        bin: &std::path::Path,
        name: &str,
        version: &str,
    ) {
        let install = ["install", name, "--version", version, "--locked"];
        if Setup::output(Command::new(bin.join(name)).arg("--version"))
            .is_some_and(|v| v.contains(version))
        {
            s.say(format!("{name}: {version}"));
        } else if Setup::quiet(Command::new(cargo).args(install)) {
            s.say(format!("{name}: {version}, in {}", bin.display()));
        } else {
            s.say(format!("{name}: not installed"));
            s.need(format!("{} {}", cargo.display(), install.join(" ")));
        }
    }

    pub fn sonar(s: &mut Setup) {
        println!("SonarQube");
        let cli = Setup::home().join(".local/share/sonarqube-cli/bin/sonar");
        let link = Setup::home().join(".local/bin/sonar");
        if !Setup::executable(&cli) {
            s.say("sonar CLI: not installed");
            s.need("install the sonar CLI (docs/development/dev-tools.md, SonarQube), then prw-dev run setup sonar");
            return;
        }
        if fs::read_link(&link).is_ok_and(|l| l == cli) {
            s.say("sonar CLI: linked in ~/.local/bin");
        } else {
            let _ = fs::create_dir_all(link.parent().unwrap_or(&link));
            let _ = fs::remove_file(&link);
            if symlink(&cli, &link).is_ok() {
                s.say("sonar CLI: linked in ~/.local/bin");
            }
        }
        if fs::read_to_string("/etc/hosts")
            .is_ok_and(|hosts| hosts.contains("host.docker.internal"))
        {
            s.say("host.docker.internal: in /etc/hosts");
        } else {
            s.say("host.docker.internal: not in /etc/hosts");
            s.need("echo '127.0.0.1 host.docker.internal' | sudo tee -a /etc/hosts");
        }
        let Some(docker) = Which::on_path("docker") else {
            s.say("Docker: not installed");
            s.need("install Docker Desktop, then prw-dev run setup sonar");
            return;
        };
        if Real.status_up() {
            s.say("server: up at localhost:9000");
            Self::check_sonar_port(s, &docker);
        } else {
            s.say("server: not up at localhost:9000");
            s.need(SONAR_RUN);
            return;
        }
        if Setup::quiet(Command::new(&cli).args(["auth", "status"])) {
            s.say("login: ok");
        } else {
            s.say("login: not logged in");
            s.need("sonar auth login --server http://host.docker.internal:9000 && sonar integrate claude --non-interactive");
        }
    }

    pub fn check_sonar_port(s: &mut Setup, docker: &std::path::Path) {
        let Some(ports) = Setup::output(Command::new(docker).args(["port", "sonarqube", "9000"]))
        else {
            return;
        };
        if ports
            .lines()
            .map(str::trim)
            .any(|line| line.starts_with("0.0.0.0") || line.starts_with("[::]"))
        {
            s.say("server port: published on all interfaces");
            s.need(format!(
                "recreate the sonarqube container bound to localhost: {SONAR_RUN}"
            ));
        }
    }

    pub fn host_of(address: &str) -> String {
        let steps = [
            regex!(r"^[a-z+]+://([^@/]*@)?"),
            regex!(r"^[^@/]*@"),
            regex!(r"[:/].*"),
        ];
        steps.iter().fold(address.to_string(), |text, step| {
            step.replace(&text, "").into_owned()
        })
    }

    pub fn check(s: &mut Setup) {
        println!("Logins");
        let host = Self::host_of(
            &Setup::git(&s.repo, &["remote", "get-url", "origin"]).unwrap_or_default(),
        );
        if host.is_empty() {
            s.say("GitHub: no origin to sign in to");
        } else if crate::github::Github::new().signed_in(&host) {
            s.say(format!("GitHub: signed in to {host}"));
        } else {
            s.say(format!("GitHub: not signed in to {host}"));
            s.need(format!(
                "add a GitHub token for {host} in PR Watch (Settings › GitHub)"
            ));
        }
        let state_dir = DevHome::of(&s.t).join("state");
        let state = if state_dir.is_dir() {
            StateDir::new(state_dir)
        } else {
            StateDir::new(s.repo.clone())
        };
        let mut installed = 0usize;
        let mut logged_in = 0usize;
        let mut missing_install = Vec::new();
        let mut missing_login = Vec::new();
        for cli in Cli::ALL {
            if cli.program().is_err() {
                s.say(format!("{}: not installed", cli.name()));
                let install = if cli == Cli::Claude {
                    "curl -fsSL https://claude.ai/install.sh | bash"
                } else {
                    "install Antigravity (agy)"
                };
                missing_install.push(install);
                continue;
            }
            installed += 1;
            match cli.provider().login_status(&state) {
                LoginStatus::SignedIn(_, _) => {
                    logged_in += 1;
                    s.say(format!("{}: logged in", cli.name()));
                }
                LoginStatus::NoAnswer(why) => {
                    s.say(format!("{}: no answer ({why})", cli.name()));
                }
                LoginStatus::SignedOut(why) => {
                    s.say(format!("{}: {why}", cli.name()));
                    missing_login
                        .push(format!("Run {} in a terminal.", cli.sign_in_command_text()));
                }
            }
        }
        if installed == 0 {
            for install in missing_install {
                s.need(install);
            }
        } else if logged_in == 0 {
            for hint in missing_login {
                s.need(hint);
            }
        }
        let words = Strings::here();
        if words.file().is_file() {
            s.say(format!("strings words: {}", words.file().display()));
        } else {
            s.say(format!(
                "strings words: {} is missing",
                words.file().display()
            ));
            s.need(format!("copy {} from another Mac by hand (one regex per line; it is in no repo, so the strings check can fail without it)", words.file().display()));
        }
    }
}
