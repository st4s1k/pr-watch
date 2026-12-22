pub(crate) mod agent;
pub mod board;
pub(crate) mod builds;
pub mod compilers;
pub mod exclude;
mod folders;
pub mod hooks;
mod machine;
mod macos;
mod ticketboard;

use crate::cmds::devhome::DevHome;
use crate::cmds::files::put_unique;
use agent::LaunchAgent;
use board::BoardTools;
use builds::BuildsPart;
use folders::Folders;
use hooks::SessionHooks;
use machine::Machine;
pub use machine::NEXTEST;
use macos::FirstStart;
use ticketboard::TicketBoard;

use serde_json::{json, Value};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PARTS: [(&str, &str); 14] = [
    ("work", "the work folders, together in pr-watch-work.noindex beside the clone (Spotlight skips a name ending in .noindex), pr-watch-work a link to it (PR_WATCH_WORK names another place), each a worktree of this clone at origin/main; and ~/.pr-watch-dev/queue, the worktree of the branch queue"),
    ("builds", "the builds volume prw-work at /Volumes/prw-work (an APFS volume made once by hand): its fsevents log and Spotlight off, the work root pr-watch-work.noindex on it with its compiler config and the lane folders made anew, pr-watch-work a link to it once no runner builds in the old main-disk folder, that folder emptied into it as its builds end, then a link too; the marks of the old builds image removed from state"),
    ("state", "the local files (state, sessions, topics, queue, mockups, usage, shots) moved once from dev/ to ~/.pr-watch-dev, while the runners are stopped; ~/.pr-watch-dev/state/ given the defaults in dev/defaults/ (gate.json, sessions.json) where it has none; a Mac whose runner never ran also gets STOPPED, its runner waits for Start on the dev board"),
    ("agent", "the LaunchAgent local.pr-watch-runner: at login prw-dev run boot, which starts the runners unless you stopped them; this shell's PATH, so it finds node, tmux, claude and agy"),
    ("board", "the dev board: node 22.18 or newer, TypeScript's tsc, one link for each skill folder of dev/skills/ and for each agent file of dev/agents/ (the dev chat's agent types), and the board's window built (board-window/, cargo)"),
    ("hooks", "the dev session's hooks in the clone's .claude/settings.local.json: the usage gate, the guard, the topic check, the session size reminder, the compaction hold, the chat's room, the open topics, the settle mod, the open-choice check, and the runner's commands allowed"),
    ("ticketboard", "the ticket board (dev/ticketboard): its program built with cargo (crates/ticketboard) and linked as ~/.local/bin/ticketboard, ~/.claude/skills/ticketboard a link to its plugin folder, the ticket-tools marketplace pointed at dev/ticketboard, and PR Watch's tickets_dir moved to the board's own config (~/.config/ticketboard/config.json)"),
    ("memory", "Claude Code memory notes for this clone: linked to dev/memory"),
    ("user-rules", "Claude Code global rules (~/.claude/rules) and ~/.claude/CLAUDE.md: linked to ~/.pr-watch-dev/queue/user-rules and user-claude.md, with size and source-note checks"),
    ("githooks", "core.hooksPath at ~/.pr-watch-dev/state/git-hooks, for every worktree: links to dev-git-hook (pre-commit, commit-msg, pre-push, post-merge)"),
    ("rust", "Rust (rustup, the minimal profile, both Mac targets), the pinned cargo-nextest and cargo-sweep"),
    ("sonar", "SonarQube for the releases' scan: the sonar CLI linked in ~/.local/bin, host.docker.internal in /etc/hosts, Docker, the server at localhost:9000 and the CLI's login; it prints what is missing and runs no sudo and no login"),
    ("macos", "times the first start of a tiny new program; over 1 s, one line says to add your terminal under System Settings › Privacy & Security › Developer Tools; it never fails setup"),
    ("check", "GitHub token in the Keychain for origin's host, Claude Code or Antigravity logged in, the strings check's words file there (~/.pr-watch-dev/strings.txt, copied by hand from another Mac); for each one missing, the one command that fixes it"),
];

const AUTO_PARTS: [(&str, &[&str]); 6] = [
    ("builds", &["dev/board-window/src/cmds/devsetup/builds.rs"]),
    ("agent", &["dev/board-window/src/cmds/devsetup/agent.rs"]),
    (
        "board",
        &[
            "dev/board-window/src/cmds/devsetup/board.rs",
            "dev/board-window/src/cmds/devsetup/compilers.rs",
            "dev/cargo-slot/src/call.rs",
            "dev/cargo-slot/src/lib.rs",
            "dev/cargo-slot/src/main.rs",
            "dev/cargo-slot/src/slots.rs",
        ],
    ),
    ("hooks", &["dev/board-window/src/cmds/devsetup/hooks.rs"]),
    (
        "ticketboard",
        &["dev/board-window/src/cmds/devsetup/ticketboard.rs"],
    ),
    (
        "githooks",
        &[
            "dev/board-window/src/cmds/devsetup/board.rs",
            "dev/board-window/src/githooks.rs",
        ],
    ),
];

pub struct Setup {
    pub t: PathBuf,
    pub repo: PathBuf,
    pub work: PathBuf,
    pub ran_before: bool,
    missing: Vec<String>,
}

impl Setup {
    pub fn parts_for_files(files: &[&str]) -> Vec<String> {
        AUTO_PARTS
            .iter()
            .filter(|(_, paths)| files.iter().any(|file| paths.contains(file)))
            .map(|(name, _)| (*name).to_string())
            .collect()
    }

    pub fn say(&self, line: impl AsRef<str>) {
        println!("  {}", line.as_ref());
    }

    pub fn need(&mut self, command: impl Into<String>) {
        self.missing.push(command.into());
    }

    pub fn say_needed(&mut self, line: String) {
        self.say(&line);
        self.need(line);
    }

    fn read_json(file: &Path, make: bool) -> Result<Option<Value>, (&'static str, String)> {
        match fs::read_to_string(file) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(make.then(|| json!({}))),
            Err(e) => Err(("cannot be read", e.to_string())),
            Ok(text) if make && text.trim().is_empty() => Ok(Some(json!({}))),
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(json) if json.is_object() => Ok(Some(json)),
                Ok(_) => Err(("does not parse", "not a JSON object".to_string())),
                Err(e) => Err(("does not parse", e.to_string())),
            },
        }
    }

    fn rewrite_json(
        &mut self,
        file: &Path,
        make: bool,
        there: &str,
        written: &str,
        change: impl FnOnce(&mut Value),
    ) {
        let f = file.display();
        let mut json = match Self::read_json(file, make) {
            Ok(Some(json)) => json,
            Ok(None) => return self.say(format!("{f}: not there, nothing to change")),
            Err((how, why)) => {
                return self.say_needed(format!("not written to {f}: it {how} ({why})"));
            }
        };
        let before = json.clone();
        change(&mut json);
        if json == before {
            return self.say(there);
        }
        let text = serde_json::to_string_pretty(&json).unwrap_or_default() + "\n";
        let _ = fs::create_dir_all(file.parent().unwrap_or(file));
        match put_unique(file, &text) {
            Ok(()) => self.say(written),
            Err(why) => self.say_needed(format!("not written to {f}: {why}")),
        }
    }

    pub fn quiet(cmd: &mut Command) -> bool {
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    pub fn output(cmd: &mut Command) -> Option<String> {
        let out = cmd
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    pub fn git(repo: &Path, args: &[&str]) -> Option<String> {
        Self::output(Command::new("git").arg("-C").arg(repo).args(args))
    }

    pub fn git_signed(tools: &Path, repo: &Path, args: &[&str]) -> Option<String> {
        Self::output(
            Command::new("git")
                .arg("-C")
                .arg(repo)
                .env("GIT_TERMINAL_PROMPT", "0")
                .args(crate::github::Github::git_credential_args(tools))
                .args(args),
        )
    }

    pub fn executable(path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    pub fn home() -> PathBuf {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
    }

    pub fn build_release(&mut self, part: &str, label: &str, name: &str, manifest: &Path) {
        let cargo = Self::home().join(".cargo/bin/cargo");
        if !Self::executable(&cargo) {
            self.say(format!("{label}: no cargo yet"));
            self.need(format!(
                "prw-dev run setup rust, then prw-dev run setup {part}"
            ));
        } else if Self::quiet(
            Command::new(&cargo)
                .args(["build", "--release", "--manifest-path"])
                .arg(manifest),
        ) {
            self.say(format!("{label}: {name} built"));
        } else {
            self.say(format!("{label}: the build failed"));
            self.need(format!(
                "{} build --release --manifest-path {}",
                cargo.display(),
                manifest.display()
            ));
        }
    }

    fn usage() {
        println!("prw-dev run setup [part]...  this Mac ready to develop pr-watch from this clone: every part below, or only those named");
        for (name, words) in PARTS {
            println!("{name:<11} {words}");
        }
    }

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
        if parts
            .iter()
            .any(|p| !PARTS.iter().any(|(name, _)| name == p))
        {
            Self::usage();
            return 2;
        }
        let work = std::env::var_os("PR_WATCH_WORK")
            .filter(|w| !w.is_empty())
            .map_or_else(
                || repo.parent().unwrap_or(&repo).join("pr-watch-work"),
                PathBuf::from,
            );
        let ran_before = DevHome::of(&t).join("state/queue.log").exists();
        let mut s = Setup {
            t,
            repo,
            work,
            ran_before,
            missing: Vec::new(),
        };
        let picked: Vec<&str> = if parts.is_empty() {
            PARTS.iter().map(|(name, _)| *name).collect()
        } else {
            parts.iter().map(String::as_str).collect()
        };
        for part in picked {
            match part {
                "work" => Folders::work(&mut s),
                "builds" => BuildsPart::ensure(&mut s),
                "state" => Folders::state(&mut s),
                "agent" => LaunchAgent::ensure(&mut s),
                "board" => BoardTools::board(&mut s),
                "hooks" => SessionHooks::ensure(&mut s),
                "ticketboard" => TicketBoard::ensure(&mut s),
                "memory" => Folders::memory(&mut s),
                "user-rules" => Folders::user_rules(&mut s),
                "githooks" => BoardTools::githooks(&mut s),
                "rust" => Machine::rust(&mut s),
                "sonar" => Machine::sonar(&mut s),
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
