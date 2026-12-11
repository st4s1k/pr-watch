use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::queue::Queue;
use crate::reader::originlock::LockFile;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use std::path::Path;
use std::process::Command;

const REF: &str = "refs/runner/lock";
const RENEW: i64 = 300;
const FREE: i64 = 1800;
const TRIES: u32 = 3;
const WHO: [&str; 4] = [
    "-c",
    "user.name=pr-watch runner",
    "-c",
    "user.email=runner@localhost",
];

pub struct Origin {
    pub q: Queue,
    pub host: String,
    pub now: i64,
}

impl Origin {
    pub fn real(tools: &Path) -> Origin {
        Origin {
            q: Queue::at(tools),
            host: Self::this_host(),
            now: Timestamp::now().as_second(),
        }
    }

    fn zoned(&self) -> Zoned {
        Timestamp::from_second(self.now)
            .unwrap_or_default()
            .to_zoned(TimeZone::system())
    }

    fn state_file(&self) -> std::path::PathBuf {
        DevHome::of(&self.q.tools).join("state/origin-lock.json")
    }

    fn this_host() -> String {
        let ask = |program: &str, args: &[&str]| {
            Command::new(program)
                .args(args)
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default()
        };
        let local = ask("scutil", &["--get", "LocalHostName"]);
        if local.is_empty() {
            ask("hostname", &[]).trim_end_matches(".local").to_string()
        } else {
            local
        }
    }

    fn utc(seconds: i64) -> String {
        Timestamp::from_second(seconds)
            .unwrap_or_default()
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string()
    }

    pub fn read(&self) -> Seen {
        let remote = self.q.branch.queue_remote();
        let git = |args: &[&str]| self.q.branch.run(&self.q.branch.repo, args, "");
        let ls = git(&["ls-remote", remote, REF]);
        if !ls.ok() {
            return Seen::Unreached;
        }
        let Some(sha) = ls.stdout.split_whitespace().next().map(str::to_string) else {
            return Seen::NoLock;
        };
        if !git(&["cat-file", "-e", &sha]).ok() {
            git(&[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-write-fetch-head",
                remote,
                REF,
            ]);
        }
        if !git(&["cat-file", "-e", &sha]).ok() {
            return Seen::Unreached;
        }
        let log = git(&["log", "-1", "--format=%ct %s", &sha]).stdout;
        let mut words = log.trim().split(' ');
        let at = words.next().and_then(|t| t.parse().ok()).unwrap_or(0);
        let words: Vec<&str> = words.collect();
        let cut = if words.len() > 1 {
            words.len() - 1
        } else {
            words.len()
        };
        Seen::Lock {
            sha,
            host: words[..cut].join(" "),
            since: words[cut..].join(" "),
            at,
        }
    }

    fn push(&self, old: &str, message: &str, at: i64) -> bool {
        let b = &self.q.branch;
        let tree = b.run(&b.repo, &["mktree"], "").stdout.trim().to_string();
        let time = format!("{at} +0000");
        let args = [&WHO[..], &["commit-tree", &tree, "-m", message]].concat();
        let commit = b
            .run_env(
                &b.repo,
                &args,
                "",
                &[("GIT_COMMITTER_DATE", &time), ("GIT_AUTHOR_DATE", &time)],
            )
            .stdout
            .trim()
            .to_string();
        let remote = b.queue_remote();
        !tree.is_empty()
            && !commit.is_empty()
            && b.run(
                &b.repo,
                &[
                    "push",
                    "--quiet",
                    &format!("--force-with-lease={REF}:{old}"),
                    remote,
                    &format!("{commit}:{REF}"),
                ],
                "",
            )
            .ok()
    }

    fn state(&self) -> Option<LockFile> {
        LockFile::parse(&std::fs::read_to_string(self.state_file()).unwrap_or_default())
    }

    fn save(&self, s: Option<&LockFile>) {
        match s.and_then(|s| serde_json::to_string(s).ok()) {
            Some(text) => {
                let _ = files::put_beside(&self.state_file(), &format!("{text}\n"));
            }
            None => {
                let _ = std::fs::remove_file(self.state_file());
            }
        }
    }

    fn offline(&self) -> String {
        let s = match self.state() {
            Some(was) if was.mine => LockFile {
                offline: true,
                ..was
            },
            _ => LockFile {
                host: String::new(),
                since: String::new(),
                mine: false,
                renewed: 0,
                offline: true,
            },
        };
        self.save(Some(&s));
        LockFile::words(Some(&s), &self.zoned())
    }

    pub fn take(&self) -> String {
        for _ in 0..TRIES {
            let (sha, host, since, at) = match self.read() {
                Seen::Unreached => return self.offline(),
                Seen::NoLock => (String::new(), String::new(), String::new(), 0),
                Seen::Lock {
                    sha,
                    host,
                    since,
                    at,
                } => (sha, host, since, at),
            };
            let held = !sha.is_empty();
            let mine = held && host == self.host;
            let mac = |since: &str, mine: bool, host: &str, renewed: i64| LockFile {
                host: host.into(),
                since: since.into(),
                mine,
                renewed,
                offline: false,
            };
            if held && !mine && self.now - at < FREE {
                let s = mac(&since, false, &host, at);
                self.save(Some(&s));
                return LockFile::words(Some(&s), &self.zoned());
            }
            let since = if mine { since } else { Self::utc(self.now) };
            if mine && self.now - at < RENEW {
                self.save(Some(&mac(&since, true, &self.host, at)));
                return String::new();
            }
            if self.push(&sha, &format!("{} {since}", self.host), self.now) {
                self.save(Some(&mac(&since, true, &self.host, self.now)));
                return String::new();
            }
        }
        self.offline()
    }

    pub fn keep_lock(&self, running: bool) {
        let Some(s) = self.state() else { return };
        if !running {
            return self.let_go();
        }
        if s.mine && (s.offline || self.now - s.renewed >= RENEW) {
            self.take();
        }
    }

    pub fn let_go(&self) {
        if let Seen::Lock { sha, host, .. } = self.read() {
            if host == self.host {
                let remote = self.q.branch.queue_remote();
                self.q.branch.run(
                    &self.q.branch.repo,
                    &[
                        "push",
                        "--quiet",
                        &format!("--force-with-lease={REF}:{sha}"),
                        remote,
                        &format!(":{REF}"),
                    ],
                    "",
                );
            }
        }
        self.save(None);
    }
}

pub enum Seen {
    Unreached,
    NoLock,
    Lock {
        sha: String,
        host: String,
        since: String,
        at: i64,
    },
}

const USAGE: &str = "usage: prw-dev run origin-lock take";

pub fn main(tools: &Path, args: &[String]) -> i32 {
    if args != ["take"] {
        eprintln!("{USAGE}");
        return 2;
    }
    let why = Origin::real(tools).take();
    if !why.is_empty() {
        println!("{why}");
    }
    0
}
