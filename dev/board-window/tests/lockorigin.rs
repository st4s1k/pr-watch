// The lock on origin (src/control/originlock.rs) on real git: one bare origin in a temp folder, a clone and a state folder for each
// of two Macs (mac-a, mac-b), and a clock each test moves. One Mac takes it and builds, the other waits and says who holds it; a
// lock 31 min old is taken, one 29 min old is not; the renewal every 5 min while a runner runs, and the lock let go once none runs;
// a renewal that does not reach origin keeps the lock and starts no new build until one does. These were node's originlock tests.
use prw_dev::control::originlock::Origin;
use prw_dev::queue::Queue;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NOW: i64 = 1_792_000_000; // 2026-10-14 17:46:40 UTC
const REF: &str = "refs/runner/lock";

fn git(folder: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A bare origin and two Macs on it
struct Lab {
    base: PathBuf,
    a: Origin,
    b: Origin,
}

impl Lab {
    fn new(name: &str) -> Lab {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("lockorigin-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        git(&base, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
        let mac = |host: &str| {
            git(&base, &["clone", "-q", "origin.git", host]);
            let repo = base.join(host);
            let tools = repo.join("dev");
            fs::create_dir_all(tools.join("state")).unwrap();
            let q = Queue::new(
                &tools,
                repo,
                PathBuf::from("/usr/bin/git"),
                std::time::Duration::from_secs(60),
            );
            Origin {
                q,
                host: host.into(),
                now: NOW,
            }
        };
        let (a, b) = (mac("mac-a"), mac("mac-b"));
        Lab { base, a, b }
    }

    fn origin(&self) -> PathBuf {
        self.base.join("origin.git")
    }

    /// The lock's message on origin, "" with none
    fn on_origin(&self) -> String {
        git(&self.origin(), &["log", "-1", "--format=%s", REF])
    }

    /// The lock's commit on origin, "" with none
    fn sha(&self) -> String {
        git(&self.origin(), &["rev-parse", "-q", "--verify", REF])
    }

    /// A lock of `host` on origin, renewed `minutes` before NOW
    fn lock_of(&self, host: &str, minutes: i64) {
        let at = NOW - minutes * 60;
        let tree = git(&self.origin(), &["mktree"]);
        let time = format!("{at} +0000");
        let since = jiff::Timestamp::from_second(at)
            .unwrap()
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        let made = Command::new("git")
            .arg("-C")
            .arg(self.origin())
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit-tree",
                &tree,
                "-m",
                &format!("{host} {since}"),
            ])
            .env("GIT_COMMITTER_DATE", &time)
            .env("GIT_AUTHOR_DATE", &time)
            .output()
            .unwrap();
        git(
            &self.origin(),
            &[
                "update-ref",
                REF,
                String::from_utf8_lossy(&made.stdout).trim(),
            ],
        );
    }
}

fn state(o: &Origin) -> String {
    fs::read_to_string(o.q.tools.join("state/origin-lock.json")).unwrap_or_default()
}

fn utc(at: i64) -> String {
    jiff::Timestamp::from_second(at)
        .unwrap()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

#[test]
fn the_first_mac_takes_it_and_the_other_says_who_holds_it() {
    let mut lab = Lab::new("first");
    assert_eq!(lab.a.take(), "");
    assert_eq!(lab.on_origin(), format!("mac-a {}", utc(NOW)));
    let since = utc(NOW);
    assert_eq!(state(&lab.a), format!("{{\"host\":\"mac-a\",\"since\":\"{since}\",\"mine\":true,\"renewed\":{NOW},\"offline\":false}}\n"));
    lab.b.now = NOW + 60;
    let why = lab.b.take();
    assert!(
        why.starts_with("another Mac runs the builds: mac-a"),
        "{why}"
    );
    assert_eq!(
        lab.on_origin(),
        format!("mac-a {since}"),
        "the other Mac pushed nothing"
    );
    assert!(
        state(&lab.b).contains("\"host\":\"mac-a\"") && state(&lab.b).contains("\"mine\":false"),
        "{}",
        state(&lab.b)
    );
}

#[test]
fn a_lock_31_min_old_is_taken_and_29_is_not() {
    let lab = Lab::new("age");
    lab.lock_of("mac-a", 31);
    assert_eq!(lab.b.take(), "", "not renewed for 31 min: free");
    assert_eq!(lab.on_origin(), format!("mac-b {}", utc(NOW)));
    let lab = Lab::new("age-29");
    lab.lock_of("mac-a", 29);
    assert!(lab
        .b
        .take()
        .starts_with("another Mac runs the builds: mac-a"));
    assert!(lab.on_origin().starts_with("mac-a "));
}

#[test]
fn renewed_every_5_min_while_a_runner_runs_and_let_go_once_none_runs() {
    let mut lab = Lab::new("renew");
    lab.a.take();
    let first = lab.sha();
    lab.a.now = NOW + 4 * 60;
    lab.a.keep_lock(true);
    assert_eq!(lab.sha(), first, "no new commit at 4 min");
    lab.a.now = NOW + 5 * 60;
    lab.a.keep_lock(true);
    assert_ne!(lab.sha(), first, "a new one at 5 min");
    assert_eq!(
        lab.on_origin(),
        format!("mac-a {}", utc(NOW)),
        "with the same since"
    );
    lab.a.keep_lock(false);
    assert_eq!(lab.sha(), "", "no runner runs: the lock is let go");
    assert_eq!(state(&lab.a), "", "and the state file is gone");
}

#[test]
fn a_lost_renewal_keeps_the_lock_and_stops_new_builds() {
    let mut lab = Lab::new("lost");
    lab.a.take();
    let moved = lab.base.join("origin-away.git");
    fs::rename(lab.origin(), &moved).unwrap();
    lab.a.now = NOW + 5 * 60;
    let why = lab.a.take();
    assert_eq!(
        why,
        "no network: the lock on origin is not renewed, so no new build starts"
    );
    assert!(
        state(&lab.a).contains("\"mine\":true") && state(&lab.a).contains("\"offline\":true"),
        "{}",
        state(&lab.a)
    );
    fs::rename(moved, lab.origin()).unwrap();
    lab.a.now = NOW + 6 * 60; // less than 5 min since the lost renewal's clock, yet it renews at once
    let first = lab.sha();
    lab.a.keep_lock(true);
    assert_ne!(
        lab.sha(),
        first,
        "the renewal that did not reach origin is made again at once"
    );
    assert!(
        state(&lab.a).contains("\"offline\":false"),
        "{}",
        state(&lab.a)
    );
}
