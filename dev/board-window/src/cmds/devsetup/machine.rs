// The parts `rust`, `sonar` and `check`: what this Mac has installed and logged in. The sudo and the login are the
// maintainer's: a sudo asks for a password and the login opens a browser (docs/development/dev-tools.md, "SonarQube").
use super::Setup;
use crate::cmds::sonar::{Real, Up};
use crate::cmds::strings::Strings;
use crate::which::Which;
use regex::Regex;
use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

const NEXTEST: &str = "0.9.150"; // the pinned cargo-nextest, a prebuilt binary
const SWEEP: &str = "0.8.0"; // the pinned cargo-sweep (target-sweep), built by cargo install
const MACHETE: &str = "0.10.1"; // the pinned cargo-machete (the finder's unused dependencies), built by cargo install

/// What this Mac has installed and logged in, as one type
pub struct Machine;

impl Machine {
    pub fn rust(s: &mut Setup) {
        println!("Rust");
        let from_env = std::env::var_os("CARGO").map(std::path::PathBuf::from);
        let cargo = from_env
            .or_else(|| Which::on_path("cargo"))
            .unwrap_or_else(|| Setup::home().join(".cargo/bin/cargo"));
        if !Setup::executable(&cargo) {
            s.say("cargo: none"); // rustup comes first by hand: no program is built without cargo
            s.need("install rustup (docs/development/dev-tools.md, \"Continue on another Mac\"), then prw-dev run setup rust");
            return;
        }
        s.say("cargo: there");
        let bin = cargo
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        if Setup::output(Command::new(bin.join("cargo-nextest")).arg("--version"))
            .is_some_and(|v| v.contains(NEXTEST))
        {
            s.say(format!("nextest: {NEXTEST}"));
        } else {
            let fetch = format!(
                "curl -LsSf https://get.nexte.st/{NEXTEST}/mac | tar zxf - -C {}",
                bin.display()
            );
            if Setup::quiet(Command::new("bash").args(["-c", &fetch])) {
                s.say(format!("nextest: {NEXTEST}, in {}", bin.display()));
            } else {
                s.say("nextest: not installed");
                s.need(fetch);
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

    /// The cargo tool `name` at `version`: kept when its --version says so, else built by `cargo install --locked`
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
        if !fs::read_link(&link).is_ok_and(|l| l == cli) {
            let _ = fs::create_dir_all(link.parent().unwrap_or(&link));
            let _ = fs::remove_file(&link);
            if symlink(&cli, &link).is_ok() {
                s.say("sonar CLI: linked in ~/.local/bin");
            }
        } else {
            s.say("sonar CLI: linked in ~/.local/bin");
        }
        if fs::read_to_string("/etc/hosts")
            .is_ok_and(|hosts| hosts.contains("host.docker.internal"))
        {
            s.say("host.docker.internal: in /etc/hosts");
        } else {
            s.say("host.docker.internal: not in /etc/hosts");
            s.need("echo '127.0.0.1 host.docker.internal' | sudo tee -a /etc/hosts");
        }
        if Which::on_path("docker").is_none() {
            s.say("Docker: not installed");
            s.need("install Docker Desktop, then prw-dev run setup sonar");
            return;
        }
        if Real.status_up() {
            s.say("server: up at localhost:9000");
        } else {
            s.say("server: not up at localhost:9000");
            s.need("docker run -d --name sonarqube --restart unless-stopped -p 9000:9000 sonarqube:community");
            return;
        }
        if Setup::quiet(Command::new(&cli).args(["auth", "status"])) {
            s.say("login: ok");
        } else {
            s.say("login: not logged in");
            s.need("sonar auth login --server http://host.docker.internal:9000 && sonar integrate claude --non-interactive");
        }
    }

    /// The host of a git address: the part between the scheme or `user@` and the first `:` or `/`
    pub fn host_of(address: &str) -> String {
        let steps = [r"^[a-z+]+://([^@/]*@)?", r"^[^@/]*@", r"[:/].*"];
        steps.iter().fold(address.to_string(), |text, step| {
            Regex::new(step)
                .expect("a pattern")
                .replace(&text, "")
                .into_owned()
        })
    }

    pub fn check(s: &mut Setup) {
        println!("Logins");
        let host = Self::host_of(
            &Setup::git(&s.repo, &["remote", "get-url", "origin"]).unwrap_or_default(),
        );
        if host.is_empty() {
            s.say("gh: no origin to log in to");
        } else if Which::on_path("gh").is_none() {
            s.say("gh: not installed");
            s.need("brew install gh");
        } else if Setup::quiet(Command::new("gh").args(["auth", "status", "--hostname", &host])) {
            s.say(format!("gh: logged in to {host}"));
        } else {
            s.say(format!("gh: not logged in to {host}"));
            s.need(format!("gh auth login --hostname {host}"));
        }
        let logged_in = Regex::new(r#""loggedIn": *true"#).expect("a pattern");
        if Which::on_path("claude").is_none() {
            s.say("Claude Code: not installed");
            s.need("curl -fsSL https://claude.ai/install.sh | bash");
        } else if Setup::output(Command::new("claude").args(["auth", "status"]))
            .is_some_and(|text| logged_in.is_match(&text))
        {
            s.say("Claude Code: logged in");
        } else {
            s.say("Claude Code: not logged in");
            s.need("claude auth login");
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

#[cfg(test)]
#[path = "tests/machine.rs"]
mod tests;
