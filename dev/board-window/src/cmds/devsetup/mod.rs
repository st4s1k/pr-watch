// `prw-dev run setup [part]...`: this Mac ready to develop pr-watch from this clone (the
// maintainer, 2026-10-13: "what if I clone the main repo, how do I continue work"). After `git clone`; again at any
// time: it changes only what is missing or points elsewhere, and says what it did. Each part is a file here; the lines it
// prints, their order and the exit codes (0 ready, 1 something still needed, 2 a wrong call) are the shell script's.
// The parts are in folders.rs (work, state, memory), agent.rs, board.rs (board, githooks), hooks.rs, ticketboard.rs,
// machine.rs (rust, sonar, check), ci.rs, macos.rs and mirror.rs (mirror, which is also `prw-dev run release-mirror`).
mod agent;
mod board;
mod ci;
mod folders;
mod hooks;
mod machine;
mod macos;
pub mod mirror;
mod ticketboard;

use crate::cmds::devhome::DevHome;
use agent::LaunchAgent;
use board::BoardTools;
use ci::CiRunners;
use folders::Folders;
use hooks::SessionHooks;
use machine::Machine;
use macos::FirstStart;
use mirror::Mirror;
use ticketboard::TicketBoard;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Each part: its name and what it does (the words of the usage)
const PARTS: [(&str, &str); 14] = [
    ("work", "the work folders, together in pr-watch-work.noindex beside the clone (Spotlight skips a name ending in .noindex), pr-watch-work a link to it (PR_WATCH_WORK names another place), each a worktree of this clone at origin/main; and dev/queue, the worktree of the branch queue"),
    ("state", "dev/state/ given the defaults in dev/defaults/ (gate.json, sessions.json) where it has none; a Mac whose runner never ran also gets STOPPED, its runner waits for Start on the dev board"),
    ("agent", "the LaunchAgent local.pr-watch-runner: at login prw-dev run boot, which starts the runners unless you stopped them; this shell's PATH, so it finds node, tmux, gh and claude"),
    ("board", "the dev board: node 22.18 or newer, TypeScript's tsc, one link for each skill folder of dev/skills/ and for each agent file of dev/agents/ (the dev chat's agent types), and the board's window built (board-window/, cargo)"),
    ("hooks", "the dev session's hooks in the clone's .claude/settings.local.json: the usage gate, the guard, the topic check, the session size reminder, the chat's room, the open topics, the settle mod, the open-choice check, and the runner's commands allowed"),
    ("ticketboard", "the ticket board (dev/ticketboard): its program built with cargo (crates/ticketboard) and linked as ~/.local/bin/ticketboard, ~/.claude/skills/ticketboard a link to its plugin folder, the ticket-tools marketplace pointed at dev/ticketboard, and PR Watch's tickets_dir moved to the board's own config (~/.config/ticketboard/config.json)"),
    ("memory", "Claude's memory notes for this clone: ~/.claude/projects/<the clone's path>/memory, a link to dev/memory"),
    ("githooks", "core.hooksPath at state/git-hooks, for every worktree: links to dev-git-hook (pre-commit, commit-msg, pre-push, post-merge)"),
    ("rust", "Rust (rustup, the minimal profile, both Mac targets), the pinned cargo-nextest and cargo-sweep"),
    ("mirror", "where origin has a second push address on github.com (the personal copy), git config prwatch.afterRelease, so bin/release.sh copies each release there; run once when set, to catch up"),
    ("sonar", "SonarQube for the releases' scan: the sonar CLI linked in ~/.local/bin, host.docker.internal in /etc/hosts, Docker, the server at localhost:9000 and the CLI's login; it prints what is missing and runs no sudo and no login"),
    ("ci", "the three systems' runners for the github.com copy: Actions on there, a macOS runner in ~/actions-runner-prw and a Linux runner in Docker (prw-linux-runner), each only when not there yet"),
    ("macos", "times the first start of a tiny new program; over 1 s, one line says to add your terminal under System Settings › Privacy & Security › Developer Tools; it never fails setup"),
    ("check", "gh logged in to origin's host, Claude Code logged in, the strings check's words file there (~/.pr-watch-dev/strings.txt, copied by hand from another Mac); for each one missing, the one command that fixes it"),
];

/// This run: the folders, whether the runner ran here before, and what this Mac still needs
pub struct Setup {
    pub t: PathBuf,    // the tools root: the clone's dev/
    pub repo: PathBuf, // the clone
    pub work: PathBuf, // the link; the folders are really in <work>.noindex
    pub ran_before: bool,
    missing: Vec<String>, // one command each
}

impl Setup {
    /// One line of a part's report
    pub fn say(&self, line: impl AsRef<str>) {
        println!("  {}", line.as_ref());
    }

    /// What this Mac still needs: the command that fixes it
    pub fn need(&mut self, command: impl Into<String>) {
        self.missing.push(command.into());
    }

    /// The program's success, its output thrown away
    pub fn quiet(cmd: &mut Command) -> bool {
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }

    /// What a program prints on success (trimmed), its errors thrown away
    pub fn output(cmd: &mut Command) -> Option<String> {
        let out = cmd.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// git in the clone
    pub fn git(repo: &Path, args: &[&str]) -> Option<String> {
        Self::output(Command::new("git").arg("-C").arg(repo).args(args))
    }

    /// gh against one host
    pub fn gh(host: &str, args: &[&str]) -> Option<String> {
        Self::output(Command::new("gh").env("GH_HOST", host).args(args))
    }

    /// A program file that runs
    pub fn executable(path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    /// This Mac's home folder
    pub fn home() -> PathBuf {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
    }

    /// `cargo build --release` of the crate at `manifest`, said as `<label>: <name> built`; no cargo, or a build that fails, is
    /// one need (with no cargo, the need ends in setup of `part`, the part that builds it)
    pub fn build_release(&mut self, part: &str, label: &str, name: &str, manifest: &Path) {
        let cargo = Self::home().join(".cargo/bin/cargo");
        if !Self::executable(&cargo) {
            self.say(format!("{label}: no cargo yet"));
            self.need(format!("prw-dev run setup rust, then prw-dev run setup {part}"));
        } else if Self::quiet(Command::new(&cargo).args(["build", "--release", "--manifest-path"]).arg(manifest)) {
            self.say(format!("{label}: {name} built"));
        } else {
            self.say(format!("{label}: the build failed"));
            self.need(format!("{} build --release --manifest-path {}", cargo.display(), manifest.display()));
        }
    }

    fn usage() {
        println!("prw-dev run setup [part]...  this Mac ready to develop pr-watch from this clone: every part below, or only those named");
        for (name, words) in PARTS {
            println!("{name:<11} {words}");
        }
    }

    /// `prw-dev run setup [part]...`: the parts in order, as they run; exit 0 ready, 1 something still needed, 2 a wrong call
    pub fn main(tools: &Path, parts: &[String]) -> i32 {
        let Ok(t) = std::fs::canonicalize(tools) else {
            eprintln!("setup: no tools folder {}", tools.display());
            return 1;
        };
        let repo = t.parent().map(Path::to_path_buf).unwrap_or_default();
        if !repo.join(".git").is_dir() {
            println!("setup: {} is not a clone's own folder (its .git is no folder): run it in the clone, not a worktree", repo.display());
            return 2;
        }
        if parts.iter().any(|p| !PARTS.iter().any(|(name, _)| name == p)) {
            Self::usage();
            return 2;
        }
        let work = std::env::var_os("PR_WATCH_WORK").filter(|w| !w.is_empty()).map(PathBuf::from).unwrap_or_else(|| repo.parent().unwrap_or(&repo).join("pr-watch-work"));
        let ran_before = DevHome::of(&t).join("state/queue.log").exists(); // before the work folders: ensuring dev/queue may write to it
        let mut s = Setup { t, repo, work, ran_before, missing: Vec::new() };
        let picked: Vec<&str> = if parts.is_empty() { PARTS.iter().map(|(name, _)| *name).collect() } else { parts.iter().map(String::as_str).collect() };
        for part in picked {
            match part {
                "work" => Folders::work(&mut s),
                "state" => Folders::state(&mut s),
                "agent" => LaunchAgent::ensure(&mut s),
                "board" => BoardTools::board(&mut s),
                "hooks" => SessionHooks::ensure(&mut s),
                "ticketboard" => TicketBoard::ensure(&mut s),
                "memory" => Folders::memory(&mut s),
                "githooks" => BoardTools::githooks(&mut s),
                "rust" => Machine::rust(&mut s),
                "mirror" => Mirror::part(&mut s),
                "sonar" => Machine::sonar(&mut s),
                "ci" => CiRunners::ensure(&mut s),
                "macos" => FirstStart::ensure(&mut s),
                _ => Machine::check(&mut s),
            }
        }
        if s.missing.is_empty() {
            println!("Ready: open Claude Code in {}.", s.repo.display());
            return 0;
        }
        println!("Still needed on this Mac, one command each:");
        for command in &s.missing {
            println!("  {command}");
        }
        1
    }
}
