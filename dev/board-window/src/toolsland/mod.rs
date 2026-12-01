pub mod checkfailed;
pub mod checkparts;
pub mod livewait;
pub mod noteedit;
pub mod notes;
pub mod partsubject;
pub mod taken;
pub mod versionclash;
pub mod world;

use crate::cmds::devhome::DevHome;
use crate::diskfull::DiskFull;
use crate::queue::text::title_of_text;
use crate::reader::parts::Parts;
use crate::session::End;
use crate::ship::push::Push;
use crate::ship::short;
use checkfailed::CheckFailed;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;
use taken::Taken;
use versionclash::VersionClash;
use world::Real;

pub const CUT_WAIT: u64 = 1800;
pub const NAMED: usize = 5;

pub static RUNNER_FILES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^runner/").expect("a fixed pattern"));

pub static NOTES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(work\.md$|specs/|mockups/|memory/|runner/charter\.md$)")
        .expect("a fixed pattern")
});

pub trait LandWorld {
    fn t(&self) -> String;
    fn wt(&self) -> String;
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    fn disk_free(&mut self) -> f64 {
        DiskFull::main_free_gb()
    }
    fn flight(&mut self, args: &[&str]);
    fn session(&mut self, task: &str, label: &str, item: &str, retry: bool) -> End;
    fn read(&mut self, path: &str) -> String;
    fn head(&mut self, dir: &str) -> String;
    fn fetch(&mut self);
    fn branch_now(&mut self) -> String;
    fn checkout_branch(&mut self, branch: &str);
    fn dirty(&mut self) -> Vec<String>;
    fn ahead(&mut self, branch: &str) -> u64;
    fn page_tests(&mut self) -> Vec<String>;
    fn on_main(&mut self) -> bool;
    fn check(&mut self, log: &str) -> bool;
    fn hold(&mut self);
    fn let_go(&mut self);
    fn hold_ship(&mut self);
    fn let_go_ship(&mut self);
    fn message(&mut self) -> String;
    fn reword(&mut self, message: &str);
    fn push(&mut self) -> bool;
    fn item_path(&mut self, item: &str) -> String;
    fn part_path(&mut self, item: &str) -> String;
    fn item_parked(&mut self, item: &str) -> bool {
        let _ = item;
        false
    }
    fn drop_part(&mut self, item: &str);
    fn joined(&mut self, _title: &str) -> Option<String> {
        None
    }
    fn drop_joined(&mut self, _title: &str) {}
    fn close_joins(&mut self, _title: &str) -> Option<String> {
        None
    }
    fn open_joins(&mut self, _title: &str) {}
    fn item_text(&mut self, item: &str) -> String;
    fn queue_done(&mut self, item: &str, sha: &str) -> bool;
    fn queue_part(&mut self, item: &str, file: &str, sha: &str) -> bool;
    fn queue_parked(&mut self, item: &str, why: &str) -> bool;
    fn changed_since(&mut self, sha: &str) -> Option<Vec<String>>;
    fn drop_tree(&mut self, branch: &str);
    fn clean_tree(&mut self);
    fn keep_left(&mut self);
    fn delete_branch(&mut self, branch: &str);
    fn take_main(&mut self) -> Taken;
    fn clone_waits(&mut self, why: &str, behind: u64) -> (String, bool);
    fn clone_told(&mut self);
    fn clone_free(&mut self);
    fn tell_dev(&mut self, line: &str) -> bool;
    fn restart(&mut self) -> String;
    fn restarting(&mut self) -> bool;
    fn rebase_on_main(&mut self) -> Option<Vec<String>>;
    fn stages(&mut self, path: &str) -> [String; 3];
    fn merge(&mut self, base: &str, main: &str, item: &str) -> Option<String>;
    fn settle(&mut self, path: &str, text: &str) -> Option<Vec<String>>;
    fn give_up(&mut self);
    fn settle_clash(&mut self, branch: &str) -> Result<(), End>;
}

pub struct ToolsLand;

impl ToolsLand {
    pub const ARGS: &'static str = "land <item> <branch> | park <item> <branch> <why> | settle";

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        std::env::set_var("LANE", "tools");
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut w = Real::at(tools);
        match words.as_slice() {
            ["land", item, branch] => Self::land(&mut w, item, branch),
            ["park", item, branch, why] => Self::park_item(&mut w, item, branch, why),
            ["settle"] => Self::settle_live(&mut w),
            _ => {
                eprintln!("usage: prw-dev run tools-land {}", Self::ARGS);
                return 2;
            }
        }
        0
    }

    pub fn notes_only(files: &[String]) -> bool {
        files.iter().all(|file| NOTES.is_match(file))
    }

    pub fn fix_prompt(t: &str, wt: &str, item: &str, branch: &str, why: &str, log: &str) -> String {
        Self::session_prompt(
            t,
            wt,
            item,
            branch,
            &format!("the runner's own check failed there: {why} (its output: {log})"),
            "find why, fix it",
            "run again only the parts that failed",
        )
    }

    fn join_prompt(t: &str, wt: &str, item: &str, branch: &str, text: &str) -> String {
        Self::session_prompt(
            t,
            wt,
            item,
            branch,
            &format!("a new part joined: {text}; build it"),
            "build it with its tests",
            "run only the parts it touches",
        )
    }

    fn session_prompt(
        t: &str,
        wt: &str,
        item: &str,
        branch: &str,
        happened: &str,
        work: &str,
        runs: &str,
    ) -> String {
        format!(
            "You are the tools runner's fix session; nobody is watching. The item \"{item}\" of the \
             pr-watch dev tools' queue was built and committed in {wt} (branch {branch}), and {happened}. In {wt} only: {work} the way the build would have (the house rules \
             of {t}/runner/prompt-tools.md apply), {runs} (`$HOME/.cargo/bin/cargo run -q --release --manifest-path board-window/Cargo.toml --bin prw-dev -- run check --no-update <those parts>`, foreground); for window, only the failing tests: `$HOME/.cargo/bin/cargo nextest run --manifest-path board-window/Cargo.toml <test name>`, never the whole window suite: the runner's check runs it again after you; and \
             commit everything (amend, or one more commit; keep the first commit's message). \
             Leave the worktree clean. Never touch {t} itself (the live folder: the running runners and the \
             dev board read it), its state/ or sessions/; never start, stop or signal a runner or a tmux session; never push, \
             never merge into main. Never end your reply while something of yours runs. End with exactly one last line: READY \
             <full sha of the branch's top commit> fix, or PARKED <why, in one line, for the maintainer>."
        )
    }

    fn said(result: &str) -> &str {
        result.split_once(' ').map_or(result, |(_, rest)| rest)
    }

    pub fn last_line(log: &str) -> String {
        log.lines().last().unwrap_or("").to_string()
    }

    fn named(files: &[String]) -> String {
        files
            .iter()
            .take(NAMED)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn verify(
        w: &mut dyn LandWorld,
        branch: &str,
        log: &str,
        passed: &str,
    ) -> Result<(), CheckFailed> {
        if w.branch_now() != branch {
            w.checkout_branch(branch);
        }
        let dirty = w.dirty();
        if !dirty.is_empty() {
            return CheckFailed::because(format!(
                "uncommitted changes in the worktree: {}",
                Self::named(&dirty)
            ));
        }
        if w.ahead(branch) == 0 {
            return CheckFailed::because(format!("nothing was committed on {branch}"));
        }
        w.fetch();
        let mut settled = false;
        if !w.on_main() {
            if let Some(clash) = VersionClash::rebase_settled(w) {
                w.flight(&[
                    "check",
                    "--note",
                    "a short session settles a clash with main",
                ]);
                while let Err(end) = w.settle_clash(branch) {
                    if !(end.limited || end.credit) {
                        let reason = if end.result.is_empty() {
                            "no result line"
                        } else if end.result.starts_with("READY") {
                            "its result is not on main"
                        } else {
                            Self::said(&end.result)
                        };
                        return Err(CheckFailed { why: format!("it clashes with main ({}) and the short session did not settle it: {reason}", Self::named(&clash)), clash: true });
                    }
                    w.say(&if end.limited {
                        format!(
                            "  the usage limit stopped the short session: again {}",
                            end.limit_wait.again
                        )
                    } else {
                        "  the API credit ran out in the short session: again in 30 min".to_string()
                    });
                    w.sleep(if end.limited {
                        end.limit_wait.seconds
                    } else {
                        CUT_WAIT
                    });
                }
                settled = true;
            }
            let wt = w.wt();
            let head = short(&w.head(&wt));
            w.say(&format!("  rebased on main: {head}"));
        }
        let pages = w.page_tests();
        if !pages.is_empty() {
            return CheckFailed::because(format!(
                "a page test in a bug or tools commit: {}",
                Self::named(&pages)
            ));
        }
        if !settled
            && !passed.is_empty()
            && w.changed_since(passed)
                .is_some_and(|since| Self::notes_only(&since))
        {
            w.say(
                "  no new check: since it passed, main gained only words or pr-watch's own files",
            );
            return Ok(());
        }
        while !w.check(log) {
            if !DiskFull::in_log(&w.read(log)) {
                return Self::check_failed(w, log);
            }
            Self::wait_for_room(w);
        }
        let last = Self::last_line(&w.read(log));
        w.say(&format!("  check passed ({last})"));
        Ok(())
    }

    fn wait_for_room(w: &mut dyn LandWorld) {
        let full = DiskFull::words(w.disk_free());
        let note = format!("{full}: checked again when there is room");
        w.say(&format!("  {note}"));
        w.flight(&["check", "--note", &note]);
        DiskFull::wait(|seconds| {
            w.sleep(seconds);
            w.disk_free()
        });
    }

    fn check_failed(w: &mut dyn LandWorld, log: &str) -> Result<(), CheckFailed> {
        let parts = format!("({})", CheckFailed::checks(&w.read(log)));
        w.say(&format!("  check failed: {parts}"));
        CheckFailed::because(format!("the check failed {parts}"))
    }

    pub fn push_tools(w: &mut dyn LandWorld) -> bool {
        w.hold_ship();
        let mut tries = 1;
        let pushed = loop {
            w.fetch();
            if !w.on_main() {
                break false;
            }
            if w.push() {
                break true;
            }
            let wait = Push::wait(tries);
            if tries == 1 || tries % 6 == 0 {
                w.say(&format!(
                    "  push failed (GitHub not reachable?): trying again every {} min",
                    wait / 60
                ));
            }
            w.sleep(wait);
            tries += 1;
        };
        w.let_go_ship();
        pushed
    }

    pub fn land_main(w: &mut dyn LandWorld) -> String {
        let wt = w.wt();
        let sha = short(&w.head(&wt));
        if Self::push_tools(w) {
            sha
        } else {
            String::new()
        }
    }

    pub fn name_part(w: &mut dyn LandWorld, item: &str) {
        let path = w.part_path(item);
        let md = w.read(&path);
        if let Some(message) = partsubject::PartSubject::part_message(&w.message(), &md) {
            w.reword(&message);
        }
    }

    pub fn queue_after(w: &mut dyn LandWorld, item: &str, sha: &str) {
        let part = w.part_path(item);
        let new = w.read(&part);
        let replaced = !new.is_empty();
        if !replaced && Parts::not_last(&w.item_text(item)) {
            w.say(&format!(
                "  \"{item}\" has parts left and its build wrote no part text: it stays queued"
            ));
            return w.drop_part(item);
        }
        let took = if !replaced {
            w.queue_done(item, sha)
        } else if !w.queue_part(item, &part, sha) {
            false
        } else if Parts::all_built(&new) {
            let title = title_of_text(&new);
            w.queue_done(if title.is_empty() { item } else { &title }, sha)
        } else {
            true
        };
        w.drop_part(item);
        if !took {
            w.say(&format!(
                "  the queue folder did not take \"{item}\" (see queue.log): it stays queued"
            ));
        }
    }

    pub fn after_live(w: &mut dyn LandWorld, changed: &[String], flight: &[&str]) {
        let board = changed.iter().any(|file| file.starts_with("devboard/"));
        let noted = |w: &mut dyn LandWorld, words: &[&str], note: &str| {
            w.flight(&[words, &["--note", note]].concat())
        };
        if !changed.iter().any(|file| RUNNER_FILES.is_match(file)) {
            return noted(
                w,
                flight,
                if board {
                    "the board reloads by itself"
                } else {
                    "live in the clone"
                },
            );
        }
        let said = w.restart();
        w.say(&format!(
            "  restart on the new files{}",
            if said.is_empty() {
                String::new()
            } else {
                format!(" ({said})")
            }
        ));
        let also = if board {
            "; the board reloads by itself"
        } else {
            ""
        };
        if !w.restarting() {
            return noted(
                w,
                flight,
                &format!("no runner to restart: each starts on the new files{also}"),
            );
        }
        noted(
            w,
            &[&["live"], &flight[1..]].concat(),
            &format!("waits for the runners' restart, each after its item{also}"),
        );
    }

    fn take_now(w: &mut dyn LandWorld) -> Taken {
        let live = w.take_main();
        if live.waits.is_empty() {
            w.clone_free();
            return live;
        }
        let (since, told) = w.clone_waits(&live.waits, live.behind);
        if !told
            && w.tell_dev(&format!(
                "Clone waits: {} · {} behind · since {since}",
                live.waits, live.behind
            ))
        {
            w.clone_told();
        }
        live
    }

    pub fn goes_live(w: &mut dyn LandWorld) {
        let live = Self::take_now(w);
        if live.waits.is_empty() {
            return Self::after_live(w, &live.moved, &["done"]);
        }
        w.say(&format!("  the clone takes it later: {}", live.waits));
        w.flight(&["live", "--note", &format!("waits: {}", live.waits)]);
    }

    pub fn settle_live(w: &mut dyn LandWorld) {
        let live = Self::take_now(w);
        if !live.waits.is_empty() {
            return;
        }
        if !live.moved.is_empty() {
            return Self::after_live(w, &live.moved, &["done", "--if", "live"]);
        }
        if !w.restarting() {
            w.flight(&[
                "done",
                "--if",
                "live",
                "--note",
                "the runners restarted on it",
            ]);
        }
    }

    pub fn park_item(w: &mut dyn LandWorld, item: &str, branch: &str, why: &str) {
        w.keep_left();
        w.drop_tree("");
        let kept = w.ahead(branch) != 0;
        if !kept {
            w.delete_branch(branch);
        }
        w.say(&format!(
            "  parked \"{item}\": {why}{}",
            if kept {
                format!(" (its branch: {branch})")
            } else {
                String::new()
            }
        ));
        w.flight(&["clear"]);
        if w.item_path(item).is_empty() {
            w.say(&format!("  park: no item \"{item}\" in the queue folder"));
        } else if !w.queue_parked(
            item,
            &format!(
                "{why}{}",
                if kept {
                    format!("; its branch: {branch}")
                } else {
                    String::new()
                }
            ),
        ) {
            w.say(&format!(
                "  the queue folder did not park \"{item}\" (see queue.log): it stays queued"
            ));
        }
        w.drop_part(item);
        w.drop_tree("");
    }

    fn stopped_parked(w: &mut dyn LandWorld, item: &str, branch: &str) {
        w.keep_left();
        w.drop_tree("");
        if w.ahead(branch) == 0 {
            w.delete_branch(branch);
        }
        w.drop_part(item);
        w.flight(&["clear"]);
        w.say(&format!("  \"{item}\" fix session stopped: not landed"));
    }

    fn wait_out(w: &mut dyn LandWorld, end: &End) {
        w.say(&if end.limited {
            format!(
                "  the usage limit stopped the fix session: the check {}",
                end.limit_wait.again
            )
        } else if end.credit {
            "  the API credit ran out in the fix session: the check again in 30 min".to_string()
        } else if end.login {
            "  the fix session was cut off (the login): the check again once it works".to_string()
        } else {
            "  the fix session was cut off (the network): the check again in 30 min".to_string()
        });
        if !end.login {
            w.sleep(if end.limited {
                end.limit_wait.seconds
            } else {
                CUT_WAIT
            });
        }
    }

    fn build_joined(w: &mut dyn LandWorld, item: &str, branch: &str, text: &str) -> bool {
        w.say(&format!(
            "  new part joins {item} in its check: a build session on its branch, then the check again"
        ));
        w.flight(&["check", "--note", "a new part joins: a build session"]);
        let task = Self::join_prompt(&w.t(), &w.wt(), item, branch, text);
        let end = w.session(&task, "fix", item, false);
        if end.result.starts_with("READY") {
            if w.joined(item).as_deref() == Some(text) {
                w.drop_joined(item);
            }
            return true;
        }
        if end.stopped && w.item_parked(item) {
            Self::stopped_parked(w, item, branch);
            return false;
        }
        if end.result.is_empty() && end.cut_off() {
            Self::wait_out(w, &end);
            return true;
        }
        let result = if end.result.is_empty() {
            "no result line"
        } else {
            Self::said(&end.result)
        };
        Self::park_item(
            w,
            item,
            branch,
            &format!("its new part did not build: {result}"),
        );
        false
    }

    pub fn land(w: &mut dyn LandWorld, item: &str, branch: &str) {
        let (t, wt) = (w.t(), w.wt());
        let log = format!(
            "{}/sessions/tools-check-{}.log",
            DevHome::of(&t).display(),
            branch.strip_prefix("tools/").unwrap_or(branch)
        );
        let (mut fixes, mut last, mut passed) = (0, false, String::new());
        loop {
            w.flight(&["check", "--note", "the runner's own check"]);
            let Err(CheckFailed { why, clash }) = Self::verify(w, branch, &log, &passed) else {
                if let Some(text) = w.joined(item) {
                    passed.clear();
                    if Self::build_joined(w, item, branch, &text) {
                        continue;
                    }
                    return;
                }
                Self::name_part(w, item);
                passed = w.head(&wt);
                w.flight(&["merge", "--note", "onto main, pushed"]);
                w.hold();
                if w.close_joins(item).is_some() {
                    w.let_go();
                    continue;
                }
                let sha = Self::land_main(w);
                if sha.is_empty() {
                    w.open_joins(item);
                    w.let_go();
                    continue;
                }
                w.say(&format!("  pushed {sha} to main"));
                Self::queue_after(w, item, &sha);
                w.open_joins(item);
                w.drop_tree(branch);
                Self::goes_live(w);
                return w.let_go();
            };
            passed.clear();
            if clash {
                return Self::park_item(w, item, branch, &why);
            }
            if fixes >= 1 && last {
                return Self::park_item(
                    w,
                    item,
                    branch,
                    &format!("{why} after a fix session (log: {log})"),
                );
            }
            let retry = fixes >= 1;
            if retry {
                w.clean_tree();
            }
            fixes = 1;
            let what = CheckFailed::what(&why);
            w.flight(&[
                "check",
                "--note",
                &format!(
                    "{}: {why}",
                    if retry {
                        "one more fix session, on Opus"
                    } else {
                        "a fix session"
                    }
                ),
                "--failed",
                &what,
            ]);
            let task = Self::fix_prompt(&t, &wt, item, branch, &why, &log);
            let mut end = w.session(&task, "fix", item, retry);
            last = retry || end.model.to_lowercase().contains("opus");
            if !last && !end.stopped && !end.cut_off() && !end.result.starts_with("READY") {
                w.say("  the fix session did not finish: one more, on Opus, high");
                w.flight(&[
                    "check",
                    "--note",
                    &format!("one more fix session, on Opus: {why}"),
                    "--failed",
                    &what,
                ]);
                w.clean_tree();
                end = w.session(&task, "fix", item, true);
                last = true;
            }
            if end.result.starts_with("READY") {
                continue;
            }
            if end.stopped && w.item_parked(item) {
                return Self::stopped_parked(w, item, branch);
            }
            if !end.result.is_empty() {
                return Self::park_item(
                    w,
                    item,
                    branch,
                    &format!("the fix session says: {}", Self::said(&end.result)),
                );
            }
            if !end.cut_off() {
                return Self::park_item(
                    w,
                    item,
                    branch,
                    "the fix session did not finish (no result line)",
                );
            }
            Self::wait_out(w, &end);
            (fixes, last) = (0, false);
        }
    }
}
