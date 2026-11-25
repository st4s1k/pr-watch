// The lock on origin (the maintainer, 2026-10-13: "Lock on origin", for two Macs that both run the runners: they would build the same
// items and clash on push). Before each build a runner takes refs/runner/lock on origin: a commit whose message is "<host> <time
// taken>", pushed with a lease on the value it read, so of two pushes only one wins. The health loop renews it every 5 min while a
// runner runs (the commit's own time is the renewal), and lets it go once none runs; Stop lets it go too. A lock not renewed for
// 30 min is free. Held by another Mac: no build starts, said with its host and since when. No network: the lock held is kept and no
// new build starts until it is renewed. What it found: state/origin-lock.json (the board's top line, `status`). Real git, no trait:
// a test sets `host` and `now` and runs it on a bare origin in a temp folder.
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::queue::Queue;
use crate::reader::originlock::LockFile;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use std::path::Path;
use std::process::Command;

const REF: &str = "refs/runner/lock";
const RENEW: i64 = 300; // seconds between two renewals
const FREE: i64 = 1800; // seconds after which a lock not renewed is free
const TRIES: u32 = 3; // reads and pushes when another runner's push came first
const WHO: [&str; 4] = [
    "-c",
    "user.name=pr-watch runner",
    "-c",
    "user.email=runner@localhost",
]; // whatever the clone's identity

/// What the lock needs of the world: the clone (git runs there, with a time limit), this Mac's name and the time
pub struct Origin {
    pub q: Queue,
    pub host: String,
    pub now: i64, // seconds since 1970
}

impl Origin {
    /// This tools folder's clone, this Mac's name and the time now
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

    /// This Mac's name: scutil's LocalHostName; when scutil gives nothing, hostname without .local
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

    /// A time as the lock's message says it: 2026-10-13T08:00:00Z
    fn utc(seconds: i64) -> String {
        Timestamp::from_second(seconds)
            .unwrap_or_default()
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string()
    }

    /// Origin's lock: its commit is fetched when it is not here (no local ref, no FETCH_HEAD: three runners ask at once)
    pub fn read(&self) -> Seen {
        let git = |args: &[&str]| self.q.branch.run(&self.q.branch.repo, args, "");
        let ls = git(&["ls-remote", "origin", REF]);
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
                "origin",
                REF,
            ]);
        }
        if !git(&["cat-file", "-e", &sha]).ok() {
            return Seen::Unreached; // not reached, or it moved meanwhile: read again at the next look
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

    /// A new lock commit of time `at` (the empty tree: the lock holds no files) pushed, with a lease on `old` ("": none there)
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
        !tree.is_empty()
            && !commit.is_empty()
            && b.run(
                &b.repo,
                &[
                    "push",
                    "--quiet",
                    &format!("--force-with-lease={REF}:{old}"),
                    "origin",
                    &format!("{commit}:{REF}"),
                ],
                "",
            )
            .ok()
    }

    /// state/origin-lock.json as it is; none when it is not there or holds no lock
    fn state(&self) -> Option<LockFile> {
        LockFile::parse(&std::fs::read_to_string(self.state_file()).unwrap_or_default())
    }

    /// state/origin-lock.json written (one line); None: removed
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

    /// Origin not reached: the lock this Mac holds is kept, marked; its words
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

    /// Before a build: the lock taken or renewed; "" when this Mac holds it, else why no build starts (said in queue.log and on the
    /// board). Its own lock renewed less than 5 min ago is not pushed again (three runners ask on one Mac)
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
        self.offline() // pushes that kept failing: read as not reached
    }

    /// Every 30 s (the health loop): the lock this Mac holds renewed every 5 min while `running` (a runner runs), and at once after a
    /// renewal that did not reach origin; no runner runs: let go
    pub fn keep_lock(&self, running: bool) {
        let Some(s) = self.state() else { return };
        if !running {
            return self.let_go();
        }
        if s.mine && (s.offline || self.now - s.renewed >= RENEW) {
            self.take();
        }
    }

    /// Stop, or no runner runs: this Mac's lock removed from origin (another Mac's is left), and the state file gone. Not reached: it is
    /// free after 30 min all the same
    pub fn let_go(&self) {
        if let Seen::Lock { sha, host, .. } = self.read() {
            if host == self.host {
                self.q.branch.run(
                    &self.q.branch.repo,
                    &[
                        "push",
                        "--quiet",
                        &format!("--force-with-lease={REF}:{sha}"),
                        "origin",
                        &format!(":{REF}"),
                    ],
                    "",
                );
            }
        }
        self.save(None);
    }
}

/// What origin holds
pub enum Seen {
    /// Origin did not answer
    Unreached,
    NoLock,
    /// The lock's commit, who took it, since when (its message) and when it was last renewed (the commit's time)
    Lock {
        sha: String,
        host: String,
        since: String,
        at: i64,
    },
}

const USAGE: &str = "usage: prw-dev run origin-lock take";

/// `prw-dev run origin-lock take`: the lock taken or renewed; why no build starts is printed ("" and nothing printed when this Mac
/// may build). Exit 0 either way, 2 a wrong call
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
