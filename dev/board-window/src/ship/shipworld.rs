// The ship's own world, read and written for real (they were the ship's entries of runner/ts/shipworld.mjs and parsefile.mjs): a
// commit's files from git, bash -n on a temp file, the fix folder, cargo there under the one cargo lock (~/.cargo/prw-test.lock,
// the tests job's too: testsjob/world.rs), the item in the runner's own queue folder, the Bugs queue's size on origin/queue. The
// fix session is a process of the built program (`prw-dev run session`, session/). A flaky test's item is the tests job's
// (testsjob/bugs.rs), queued in this process.
use super::cargo::{run_cargo, run_guard, rust_root, Run};
use super::syntax::Parsed;
use super::world::{give_up, Real};
use super::{freeze, leftovers, mark, short, Commit, SessionEnd, ShipWorld, World, MAIN};
use crate::cmds::testsweep::TestSweep;
use crate::cmds::targetsweep::TargetSweep;
use crate::control::stopworld::keep_work;
use crate::queue::text::slug_of;
use crate::queue::BRANCH;
use crate::reader::items::same_title;
use crate::session::world::filled;
use crate::testsjob::bugs::queue_flakes;
use crate::testsjob::world::Bugs;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// A parser still running after this many seconds is killed
pub const PARSE_SECONDS: u64 = 60;
const LOOK: Duration = Duration::from_secs(30); // between two looks at the item while a fix session runs

/// A new folder of this process in the temp folder
pub(crate) fn temp_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("{name}.{}.{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::create_dir_all(&dir);
    dir
}

/// The lane and needs of the item `id` that is not done, from the queue branch's file list `paths`; none for a done or unknown one
fn not_done_item(w: &Real, paths: &str, id: &str) -> Option<(String, Vec<String>)> {
    let file = format!("{id}.json");
    let rel = paths.lines().find(|p| !p.starts_with("done/") && !p.starts_with("items/") && p.rsplit('/').next() == Some(file.as_str()))?;
    let json: Value = serde_json::from_str(&w.out(&["show", &format!("origin/{BRANCH}:{rel}")])).ok()?;
    let needs = json["needs"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
    Some((json["lane"].as_str()?.to_string(), needs))
}

/// The child's end when it came within `limit`; none: it still runs
fn ended_within(child: &mut Child, limit: Duration) -> Option<Option<ExitStatus>> {
    let began = Instant::now();
    while began.elapsed() < limit {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            ended => return Some(ended.ok().flatten()),
        }
    }
    None
}

/// `text` of `path` parsed by bash -n (it was runner/ts/parsefile.mjs): its text written to a temp file the parser reads, what
/// the parser says written to another (naming `path`, not the temp file), no pipe between the two, and the parser killed after
/// `limit` (no syntax error: the check tries it once more). Found 2026-10-07: a ship hung for hours on a 677 KB file passed on
/// stdin
pub fn parse_file(path: &str, text: &str, limit: Duration) -> Parsed {
    let dir = temp_dir("pr-watch-parse");
    let (file, said) = (dir.join("script"), dir.join("said"));
    if let Err(why) = fs::write(&file, text).and_then(|()| fs::write(&said, "")) {
        give_up(&format!("{}: {why}", dir.display())); // nothing parsed: no syntax error to mend
    }
    let outs = fs::File::create(&said).and_then(|out| Ok((out.try_clone()?, out)));
    let child = outs.and_then(|(out, err)| Command::new("bash").arg("-n").arg(&file).stdin(Stdio::null()).stdout(out).stderr(err).spawn());
    let ended = child.ok().map(|mut child| {
        let ended = ended_within(&mut child, limit);
        if ended.is_none() {
            let _ = child.kill();
            let _ = child.wait();
        }
        ended
    });
    let words = fs::read_to_string(&said).unwrap_or_default().replace(&file.display().to_string(), path);
    let _ = fs::remove_dir_all(&dir);
    Parsed { ok: ended.flatten().flatten().is_some_and(|status| status.success()), said: words, timed_out: ended == Some(None) }
}

/// A fix session's end as `prw-dev run session` wrote it
pub fn session_end(json: &Value) -> SessionEnd {
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    let flag = |key: &str| json[key].as_bool().unwrap_or(false);
    SessionEnd {
        result: text(&json["result"]),
        model: text(&json["model"]),
        limited: flag("limited"),
        offline: flag("offline"),
        login: flag("login"),
        credit: flag("credit"),
        stopped: flag("stopped"),
        limit_seconds: json["limitWait"]["seconds"].as_f64().map_or(0, |seconds| seconds.max(0.0).ceil() as u64),
        limit_again: text(&json["limitWait"]["again"]),
    }
}

impl Real {
    pub(super) fn fix(&self) -> PathBuf {
        self.work.join(&self.lane.fix)
    }

    /// `dir` a clean worktree of the clone at `sha`; what was left changed there dropped (the runner's own folder)
    fn tree_at(&self, dir: &Path, sha: &str) -> bool {
        if dir.is_dir() {
            return self.q.branch.run(dir, &["checkout", "-q", "-f", "--detach", sha], "").ok() && self.q.branch.run(dir, &["reset", "-q", "--hard", sha], "").ok();
        }
        self.git(&["worktree", "add", "-q", "--detach", &dir.display().to_string(), sha]).ok()
    }

    /// The tests that failed in the full run and passed alone ("binary name" pairs): flaky.log and an item for each
    fn flaky(&mut self, sha: &str, tests: &[String]) {
        let lines: Vec<String> = tests.iter().map(|test| format!("FAIL {}: failed in the full run, passed alone", test.replacen(' ', "::", 1))).collect();
        queue_flakes(&mut Bugs(self), sha, &lines);
    }
}

impl ShipWorld for Real {
    fn changed(&mut self, sha: &str) -> Vec<String> {
        self.out(&["diff", "--name-only", &format!("{MAIN}...{sha}")]).lines().filter(|l| !l.is_empty()).map(String::from).collect()
    }

    fn file_at(&mut self, sha: &str, path: &str) -> Option<String> {
        let shown = self.git(&["show", &format!("{sha}:{path}")]);
        shown.ok().then_some(shown.stdout)
    }

    fn parse(&mut self, path: &str, text: &str) -> Parsed {
        parse_file(path, text, Duration::from_secs(PARSE_SECONDS))
    }

    fn write(&mut self, path: &str, text: &str) {
        let _ = Path::new(path).parent().map(fs::create_dir_all);
        let _ = fs::write(path, text);
    }

    fn log_of(&mut self, kind: &str, sha: &str) -> String {
        self.q.tools.join("sessions").join(format!("{kind}-{}.log", short(sha))).display().to_string()
    }

    /// A replay's clash is settled here too (rebaseworld.rs)
    fn fix_tree(&mut self, sha: &str) -> bool {
        let fix = self.fix();
        // a doctor may be working here (2026-10-29): what is uncommitted goes on a stopped/ branch, not wiped
        if let Some((branch, _)) = keep_work(&self.q, &fix, "fix", "Left in the fix folder") {
            self.say(&format!("kept what the fix folder had uncommitted: branch {branch}"));
        }
        self.tree_at(&fix, sha) && self.q.branch.run(&fix, &["clean", "-fdq"], "").ok() // no file a session left
    }

    /// fmt and clippy run before the lock; the tests wait for it. After them its test binaries and what they started are ended,
    /// what the killed ones left in the temp folder goes, and the build files this run did not use
    fn cargo(&mut self, sha: &str, log: &str, guard_only: bool) -> Vec<String> {
        let (fix, tools, build) = (self.fix(), self.q.tools.clone(), short(sha));
        let home = super::cargo::home();
        let lock = home.join("prw-test.lock"); // one full cargo test run at a time on this Mac
        if let Err(why) = TargetSweep::stamp(&fix) {
            self.say(&format!("  target-sweep: {why}"));
        }
        let mut flakes: Vec<String> = vec![];
        let mut around = |run: &mut Run| {
            self.say(&format!("  {build} waits for the cargo lock"));
            let what = format!("cargo tests of {build}");
            self.take_lock(&lock, &what, &format!("runs {what}"), Some(Path::new(log)));
            self.say(&format!("  {build} runs cargo tests"));
            let bad = run();
            let ended = leftovers::end(&fix, "cargo check", &tools);
            if !ended.is_empty() {
                self.say(&ended);
            }
            let _ = TestSweep::run(&tools, &[fix.display().to_string()]);
            let _ = fs::remove_dir_all(&lock);
            bad
        };
        let run_steps = if guard_only { run_guard } else { run_cargo };
        let bad = run_steps(&rust_root(&fix), Path::new(log), &home.join("bin/cargo"), &mut around, &mut |tests| flakes.extend_from_slice(tests));
        if !flakes.is_empty() {
            self.flaky(sha, &flakes);
        }
        if let Err(why) = TargetSweep::used(&tools, &fix) {
            self.say(&format!("  target-sweep: {why}"));
        }
        bad
    }

    fn base_commits(&mut self, sha: &str) -> Vec<Commit> {
        let log = self.out(&["log", "--reverse", "--format=%H %s", &format!("{MAIN}..{sha}")]);
        let commit = |line: &str| line.split_once(' ').map(|(sha, subject)| Commit { sha: sha.to_string(), subject: subject.to_string() });
        log.lines().filter_map(commit).collect()
    }

    fn names_item(&mut self, subject: &str) -> bool {
        self.q.items_in("queued", &self.lane.folder).iter().any(|item| same_title(&item.title, subject))
    }

    fn item_text(&mut self, title: &str) -> Option<String> {
        let names = self.q.exact(&self.lane.folder, title);
        let [name] = names.as_slice() else { return None };
        self.words(&self.lane.folder, name)
    }

    fn item_done(&mut self, title: &str, sha: &str) -> bool {
        let shas = self.q.shipped_shas(&self.lane.folder, title);
        if shas.is_empty() {
            return false;
        }
        let cherry = self.out(&["cherry", MAIN, sha]);
        shas.iter().any(|done| sha.starts_with(done.as_str())) || (!cherry.is_empty() && !cherry.contains('+'))
    }

    fn parked_slug(&mut self, title: &str) -> Option<String> {
        self.q.find(&self.lane.folder, title, "parked", true).map(|_| slug_of(title))
    }

    /// The bugs queued at the last release that are still queued (freeze.rs); 0 for a VIP item's ship (VIP=1) and when the look
    /// failed (offline, no queue folder here). Only the feature runner's ship asks (ship.rs)
    fn bugs_queued(&mut self) -> usize {
        if std::env::var("VIP").is_ok_and(|vip| vip == "1") {
            return 0;
        }
        let Some(left) = freeze::left(self, "bugs") else { return 0 };
        let paths = self.out(&["ls-tree", "-r", "--name-only", &format!("origin/{BRANCH}")]);
        let mut look = |id: &str| not_done_item(self, &paths, id);
        let mut count = 0;
        for id in left {
            let needs = look(&id).map(|(_, needs)| needs).unwrap_or_default();
            count += usize::from(!freeze::needs_app_item(&needs, &mut look)); // a bug that waits for an app item does not hold the runner
        }
        count
    }

    /// The session runs in the built program (`prw-dev run session fix <clone> <end file> <prompt> ...`, session/cmd.rs), a process
    /// of its own beside this ship; what it says shows on the pane as it comes. The item is looked at before it starts and every
    /// 30 s after: once it ended, the over file ends the session's wait to start. A session's process that failed ends this ship
    fn fix_session(&mut self, prompt: &str, retry: bool, sha: &str, title: &str, seen: Option<&str>) -> SessionEnd {
        let dir = temp_dir("pr-watch-fix");
        let (end, over) = (dir.join("end.json"), dir.join("over"));
        let mut part = self.own_part(&["session", "fix"]);
        part.arg(&self.q.branch.repo).arg(&end).arg(filled(self, prompt));
        part.args(retry.then_some("--retry")).arg("--over").arg(&over);
        if !self.answer.is_empty() {
            part.args(["--started", &self.answer]);
        }
        part.env("PRW_SESSION_LOOP", std::process::id().to_string()); // it ends itself once this ship is gone
        let look = |w: &mut Real| {
            if !over.exists() && mark::item_ended(w, sha, title, seen).is_some() {
                let _ = fs::write(&over, "");
            }
        };
        look(self); // before the start
        let status = part.spawn().ok().and_then(|mut child| loop {
            match ended_within(&mut child, LOOK) {
                Some(ended) => break ended,
                None => look(self),
            }
        });
        let json = fs::read_to_string(&end).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let _ = fs::remove_dir_all(&dir);
        match json.filter(|_| status.is_some_and(|status| status.success())) {
            Some(json) => session_end(&json),
            None => give_up(&format!("the fix session's part failed in prw-dev ({})", status.and_then(|s| s.code()).map_or("no exit status".to_string(), |code| code.to_string()))),
        }
    }
}
