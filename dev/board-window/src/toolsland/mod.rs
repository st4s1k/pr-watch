pub mod checkfailed;
pub mod clock;
pub mod git;
mod leftwork;
pub mod partsubject;
pub mod queue;
pub mod rebase;
pub mod run;
pub mod unfinished;
pub mod unkept;
pub mod world;

use crate::cmds::devhome::DevHome;
use crate::diskfull::DiskFull;
use crate::program::Program;
use crate::queue::text::title_of_text;
use crate::reader::parts::Parts;
use crate::session::End;
use crate::ship::push::Push;
use crate::ship::shipped::Shipped;
use crate::ship::short;
use crate::ship::taken::Taken;
use crate::ship::train::TrainResult;
use checkfailed::CheckFailed;
use clock::Clock;
use git::Git;
use queue::{LandQueue, PartWords};
use rebase::LandRebase;
use regex::Regex;
use run::LandRun;
use std::path::Path;
use std::sync::LazyLock;
use unfinished::Unfinished;
use unkept::Unkept;
use world::Real;

pub const CUT_WAIT: u64 = 1800;
pub const NAMED: usize = 5;

pub static NOTES: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"^(work\.md$|specs/|mockups/|memory/|runner/charter\.md$)")
});

pub struct ToolsLand<'a> {
    clock: &'a dyn Clock,
    git: &'a dyn Git,
    rebase: &'a dyn LandRebase,
    queue: &'a dyn LandQueue,
    run: &'a dyn LandRun,
}

impl<'a> ToolsLand<'a> {
    pub const ARGS: &'static str = "land <item> <branch> | park <item> <branch> <why> | settle";

    pub fn new(
        clock: &'a dyn Clock,
        git: &'a dyn Git,
        rebase: &'a dyn LandRebase,
        queue: &'a dyn LandQueue,
        run: &'a dyn LandRun,
    ) -> Self {
        Self {
            clock,
            git,
            rebase,
            queue,
            run,
        }
    }
}

impl ToolsLand<'_> {
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        std::env::set_var("LANE", "tools");
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let w = Real::at(tools);
        let land = ToolsLand::new(&w, &w, &w, &w, &w);
        match words.as_slice() {
            ["land", item, branch] => land.land(item, branch),
            ["park", item, branch, why] => land.park_item(item, branch, why),
            ["settle"] => land.settle_live(),
            _ => {
                eprintln!("usage: prw-dev run tools-land {}", Self::ARGS);
                return 2;
            }
        }
        0
    }
}

impl ToolsLand<'_> {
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
        let again = Program::check_line("", "<those parts>");
        format!(
            "You are the tools runner's fix session; nobody is watching. The item \"{item}\" of the \
             pr-watch dev tools' queue was built and committed in {wt} (branch {branch}), and {happened}. In {wt} only: {work} the way the build would have (the house rules \
             of {t}/runner/prompt-tools.md apply), {runs} (`{again}`, foreground); for window, only the failing tests: `$HOME/.cargo/bin/cargo nextest run --manifest-path board-window/Cargo.toml <test name>`, never the whole window suite: the runner's check runs it again after you; and \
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

    pub fn verify(&self, branch: &str, log: &str, passed: &str) -> Result<(), CheckFailed> {
        if self.git.branch_now() != branch {
            self.git.checkout_branch(branch);
        }
        let dirty = self.git.dirty();
        if !dirty.is_empty() {
            return CheckFailed::because(format!(
                "uncommitted changes in the worktree: {}",
                Self::named(&dirty)
            ));
        }
        let count = self.git.ahead(branch);
        let nothing = || CheckFailed::because(format!("nothing was committed on {branch}"));
        if count == Some(0) {
            return nothing();
        }
        self.git.fetch();
        if count.is_none() && self.git.ahead(branch) == Some(0) {
            return nothing();
        }
        let mut settled = false;
        if !self.git.on_main() {
            if let Some(clash) = self.rebase.rebase_on_main() {
                self.rebase.give_up();
                self.run.flight(&[
                    "check",
                    "--note",
                    "a short session settles a clash with main",
                ]);
                while let Err(end) = self.rebase.settle_clash(branch) {
                    if !(end.limited || end.cutoff.credit) {
                        let reason = if end.result.is_empty() {
                            "no result line"
                        } else if end.result.starts_with("READY") {
                            "its result is not on main"
                        } else {
                            Self::said(&end.result)
                        };
                        return Err(CheckFailed { why: format!("it clashes with main ({}) and the short session did not settle it: {reason}", Self::named(&clash)), clash: true });
                    }
                    self.run.say(&if end.limited {
                        format!(
                            "  the usage limit stopped the short session: again {}",
                            end.limit_wait.again
                        )
                    } else {
                        "  the API credit ran out in the short session: again in 30 min".to_string()
                    });
                    let why = if end.limited {
                        crate::standing::WaitWhy::Room
                    } else {
                        crate::standing::WaitWhy::CreditUsedUp
                    };
                    crate::standing::update_current(|s, now| s.set_wait(why, None, now));
                    self.clock.sleep(if end.limited {
                        end.limit_wait.seconds
                    } else {
                        CUT_WAIT
                    });
                    crate::standing::update_current(crate::standing::Standing::clear_wait);
                }
                settled = true;
            }
            let wt = self.git.wt();
            let head = short(&self.git.head(&wt));
            self.run.say(&format!("  rebased on main: {head}"));
        }
        let pages = self.run.page_tests();
        if !pages.is_empty() {
            return CheckFailed::because(format!(
                "a page test in a bug or tools commit: {}",
                Self::named(&pages)
            ));
        }
        if !settled
            && !passed.is_empty()
            && self
                .git
                .changed_since(passed)
                .is_some_and(|since| Self::notes_only(&since))
        {
            self.run.say(
                "  no new check: since it passed, main gained only words or pr-watch's own files",
            );
            return Ok(());
        }
        self.run.drop_ignored();
        while !self.run.check(log) {
            if !DiskFull::in_log(&self.run.read(log)) {
                return self.check_failed(log);
            }
            self.wait_for_room();
        }
        let last = Self::last_line(&self.run.read(log));
        self.run.say(&format!("  check passed ({last})"));
        Ok(())
    }

    fn wait_for_room(&self) {
        let full = DiskFull::words(self.run.disk_free());
        let note = format!("{full}: checked again when there is room");
        self.run.say(&format!("  {note}"));
        self.run.flight(&["check", "--note", &note]);
        crate::standing::update_current(|s, now| {
            s.set_wait(crate::standing::WaitWhy::DiskFull, None, now);
        });
        DiskFull::wait(|seconds| {
            self.clock.sleep(seconds);
            self.run.disk_free()
        });
        crate::standing::update_current(crate::standing::Standing::clear_wait);
    }

    fn check_failed(&self, log: &str) -> Result<(), CheckFailed> {
        let parts = format!("({})", CheckFailed::checks(&self.run.read(log)));
        self.run.say(&format!("  check failed: {parts}"));
        CheckFailed::because(format!("the check failed {parts}"))
    }

    pub fn push_tools(&self) -> bool {
        let mut tries = 1;
        loop {
            self.run.hold_ship();
            self.git.fetch();
            let on_main = self.git.on_main();
            let pushed = on_main && self.git.push();
            self.run.let_go_ship();
            if !on_main || pushed {
                break pushed;
            }
            let wait = Push::wait(tries);
            if tries == 1 || tries % 6 == 0 {
                self.run.say(&format!(
                    "  push failed (GitHub not reachable?): trying again every {} min",
                    wait / 60
                ));
            }
            crate::standing::update_current(|s, now| {
                s.set_wait(crate::standing::WaitWhy::PushRetry, None, now);
            });
            crate::pausespan::PauseSpan::of("push").in_scope(|| self.clock.sleep(wait));
            crate::standing::update_current(crate::standing::Standing::clear_wait);
            tries += 1;
        }
    }

    pub fn land_main(&self) -> String {
        let wt = self.git.wt();
        let sha = short(&self.git.head(&wt));
        if self.push_tools() {
            sha
        } else {
            String::new()
        }
    }

    pub fn name_part(&self, item: &str) {
        let path = self.queue.part_path(item);
        let md = self.run.read(&path);
        if let Some(message) = partsubject::PartSubject::part_message(&self.git.message(), &md) {
            self.git.reword(&message);
        }
    }

    fn built_before(&self, item: &str, branch: &str) -> bool {
        let path = self.queue.part_path(item);
        if self.git.ahead(branch) != Some(0) || !Parts::all_built(&self.run.read(&path)) {
            return false;
        }
        let wt = self.git.wt();
        let sha = short(&self.git.head(&wt));
        self.run.hold();
        self.run.say(&format!(
            "  \"{item}\": every part is already on main: it leaves the queue"
        ));
        self.queue_after(item, &sha);
        self.queue.drop_parked(item);
        self.git.drop_tree(branch);
        self.run.let_go();
        true
    }

    pub fn queue_after(&self, item: &str, sha: &str) {
        let part = self.queue.part_path(item);
        let new = self.run.read(&part);
        let replaced = !new.is_empty();
        if !replaced && Parts::not_last(&self.queue.item_text(item)) {
            self.run.say(&format!(
                "  \"{item}\" has parts left and its build wrote no part text: it stays queued"
            ));
            return self.queue.drop_part(item);
        }
        let took = if replaced {
            match self.queue.queue_part(item, &part, sha) {
                PartWords::Parked => return,
                PartWords::NotTaken => false,
                PartWords::In => {
                    self.queue.drop_part(item);
                    let title = title_of_text(&new);
                    let title = if title.is_empty() { item } else { &title };
                    !Parts::all_built(&new) || self.queue.queue_done(title, sha)
                }
            }
        } else {
            self.queue.drop_part(item);
            self.queue.queue_done(item, sha)
        };
        if took {
            self.queue.drop_parked(item);
        } else {
            self.run.say(&format!(
                "  the queue folder did not take \"{item}\" (see queue.log): it stays queued"
            ));
        }
    }

    fn after_live(&self, flight: &[&str]) {
        self.run
            .flight(&[flight, &["--note", "live in the clone"]].concat());
    }

    pub fn goes_live(&self) {
        let why = match self.rebase.take_main() {
            Taken::Live => return self.after_live(&["done"]),
            Taken::Busy => "another lane brings main into it now".to_string(),
            Taken::Waits { why, .. } => why,
        };
        self.run.say(&Taken::later(&why));
        self.run
            .flight(&["live", "--note", &format!("waits: {why}")]);
    }

    pub fn settle_live(&self) {
        if self.rebase.take_main() == Taken::Live {
            self.after_live(&["done", "--if", "live"]);
        }
    }

    fn clear_tree(&self) -> Result<(), Unkept> {
        self.run
            .keep_left()
            .inspect_err(|unkept| self.run.say(&format!("  {unkept}")))?;
        self.git.drop_tree("");
        Ok(())
    }

    pub fn park_item(&self, item: &str, branch: &str, why: &str) {
        let left = self.clear_tree();
        let kept = self.settle_branch(branch);
        if kept.is_some() {
            self.queue.keep_parked(item, branch);
        }
        self.run.say(&format!(
            "  parked \"{item}\": {why}{}",
            kept.as_ref()
                .map_or_else(String::new, |kept| format!(" (its branch: {kept})"))
        ));
        self.run.flight(&["clear"]);
        if self.queue.item_path(item).is_empty() {
            self.run
                .say(&format!("  park: no item \"{item}\" in the queue folder"));
        } else if !self.queue.queue_parked(
            item,
            &format!(
                "{why}{}{}",
                if kept.is_some() {
                    format!("; its branch: {branch}")
                } else {
                    String::new()
                },
                left.as_ref().map_or_else(
                    |unkept| format!("; its folder: {}", unkept.folder),
                    |()| String::new()
                )
            ),
        ) {
            self.run.say(&format!(
                "  the queue folder did not park \"{item}\" (see queue.log): it stays queued"
            ));
        }
        self.queue.drop_part(item);
        if left.is_ok() {
            self.git.drop_tree("");
        }
    }

    fn settle_branch(&self, branch: &str) -> Option<String> {
        match self.git.ahead(branch) {
            Some(0) => {
                self.git.delete_branch(branch);
                None
            }
            Some(_) => Some(branch.to_string()),
            None => Some(format!("{branch}; git could not count its commits")),
        }
    }

    pub fn leave_build(&self, branch: &str, how: Unfinished) {
        if self.clear_tree().is_err() {
            return;
        }
        if let Some(kept) = self.settle_branch(branch) {
            self.run
                .say(&format!("  kept {}: branch {kept}", how.wrote()));
        }
    }

    pub fn stopped_parked(&self, item: &str, branch: &str) {
        self.leave_build(branch, Unfinished::Stopped);
        self.queue.drop_part(item);
        self.run.flight(&["clear"]);
        self.run
            .say(&format!("  \"{item}\" session stopped: not landed"));
    }

    fn wait_out(&self, end: &End) {
        self.run.say(&if end.limited {
            format!(
                "  the usage limit stopped the fix session: the check {}",
                end.limit_wait.again
            )
        } else if end.cutoff.credit {
            "  the API credit ran out in the fix session: the check again in 30 min".to_string()
        } else if end.cutoff.login {
            "  the fix session was cut off (the login): the check again once it works".to_string()
        } else {
            "  the fix session was cut off (the network): the check again in 30 min".to_string()
        });
        if end.cutoff.login {
            crate::standing::update_current(|s, now| {
                s.set_wait(crate::standing::WaitWhy::Login, None, now);
            });
        } else {
            let why = if end.limited {
                crate::standing::WaitWhy::Room
            } else if end.cutoff.credit {
                crate::standing::WaitWhy::CreditUsedUp
            } else {
                crate::standing::WaitWhy::Network
            };
            crate::standing::update_current(|s, now| s.set_wait(why, None, now));
            self.clock.sleep(if end.limited {
                end.limit_wait.seconds
            } else {
                CUT_WAIT
            });
            crate::standing::update_current(crate::standing::Standing::clear_wait);
        }
    }

    fn build_joined(&self, item: &str, branch: &str, text: &str) -> bool {
        self.run.say(&format!(
            "  new part joins {item} in its check: a build session on its branch, then the check again"
        ));
        self.run
            .flight(&["check", "--note", "a new part joins: a build session"]);
        let task = Self::join_prompt(&self.run.t(), &self.git.wt(), item, branch, text);
        let end = self.run.session(&task, "fix", item, false);
        if end.result.starts_with("READY") {
            if self.queue.joined(item).as_deref() == Some(text) {
                self.queue.drop_joined(item);
            }
            return true;
        }
        if end.stopped && self.queue.item_parked(item) {
            self.stopped_parked(item, branch);
            return false;
        }
        if end.result.is_empty() && end.cut_off() {
            self.wait_out(&end);
            return true;
        }
        let result = if end.result.is_empty() {
            "no result line"
        } else {
            Self::said(&end.result)
        };
        self.park_item(
            item,
            branch,
            &format!("its new part did not build: {result}"),
        );
        false
    }

    pub fn land(&self, item: &str, branch: &str) {
        let span = tracing::info_span!(
            "ship",
            lane = "tools",
            item = tracing::field::Empty,
            result = tracing::field::Empty
        );
        if !item.is_empty() {
            span.record("item", item);
        }
        let how = span.in_scope(|| self.land_in_span(item, branch));
        span.record("result", how.word());
    }

    fn land_in_span(&self, item: &str, branch: &str) -> Shipped {
        let (t, wt) = (self.run.t(), self.git.wt());
        let log = format!(
            "{}/sessions/tools-check-{}.log",
            DevHome::of(&t).display(),
            branch.strip_prefix("tools/").unwrap_or(branch)
        );
        if self.built_before(item, branch) {
            return Shipped::Shipped;
        }
        let (mut fixes, mut last, mut passed) = (0, false, String::new());
        loop {
            self.run
                .flight(&["check", "--note", "the runner's own check"]);
            let mut fix_log = log.clone();
            let can_train = passed.is_empty()
                && self.git.branch_now() == branch
                && self.git.dirty().is_empty()
                && self.git.ahead(branch).is_some_and(|count| count > 0)
                && self.run.page_tests().is_empty();
            let outcome = if can_train {
                if let Some(text) = self.queue.close_joins(item) {
                    passed.clear();
                    if self.build_joined(item, branch, &text) {
                        continue;
                    }
                    return Shipped::Parked;
                }
                let head = self.git.head(&wt);
                let landed = self.run.train_land(item, branch, &head);
                self.queue.open_joins(item);
                match landed {
                    Some(TrainResult::Shipped { sha }) => {
                        self.run.say(&format!("  pushed {} to main", short(&sha)));
                        self.run.hold();
                        self.git.drop_tree(branch);
                        self.goes_live();
                        self.run.let_go();
                        return Shipped::Shipped;
                    }
                    Some(TrainResult::Stopping) => return Shipped::Stopping,
                    Some(TrainResult::Failed {
                        bad,
                        log: train_log,
                        ..
                    }) => {
                        if !train_log.is_empty() {
                            fix_log = train_log;
                        }
                        let checks = if bad.is_empty() {
                            "check".to_string()
                        } else {
                            bad.join(" ")
                        };
                        Err(CheckFailed {
                            why: format!("the check failed ({checks})"),
                            clash: false,
                        })
                    }
                    Some(TrainResult::Conflict { .. } | TrainResult::NoCi) | None => {
                        self.verify(branch, &log, &passed)
                    }
                }
            } else {
                self.verify(branch, &log, &passed)
            };
            let Err(CheckFailed { why, clash }) = outcome else {
                if let Some(text) = self.queue.joined(item) {
                    passed.clear();
                    if self.build_joined(item, branch, &text) {
                        continue;
                    }
                    return Shipped::Parked;
                }
                self.name_part(item);
                passed = self.git.head(&wt);
                self.run.flight(&["merge", "--note", "onto main, pushed"]);
                self.run.hold();
                if self.queue.close_joins(item).is_some() {
                    self.run.let_go();
                    continue;
                }
                let sha = self.land_main();
                if sha.is_empty() {
                    self.queue.open_joins(item);
                    self.run.let_go();
                    continue;
                }
                self.run.say(&format!("  pushed {sha} to main"));
                self.queue_after(item, &sha);
                self.queue.open_joins(item);
                self.git.drop_tree(branch);
                self.goes_live();
                self.run.let_go();
                return Shipped::Shipped;
            };
            passed.clear();
            if clash {
                self.park_item(item, branch, &why);
                return Shipped::Parked;
            }
            if fixes >= 1 && last {
                self.park_item(
                    item,
                    branch,
                    &format!("{why} after a fix session (log: {fix_log})"),
                );
                return Shipped::Parked;
            }
            let retry = fixes >= 1;
            if retry {
                self.git.clean_tree();
            }
            fixes = 1;
            let what = CheckFailed::what(&why);
            self.run.flight(&[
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
            let task = Self::fix_prompt(&t, &wt, item, branch, &why, &fix_log);
            let mut end = self.run.session(&task, "fix", item, retry);
            last = retry || end.model.to_lowercase().contains("opus");
            if !last && !end.stopped && !end.cut_off() && !end.result.starts_with("READY") {
                self.run
                    .say("  the fix session did not finish: one more, on Opus, high");
                self.run.flight(&[
                    "check",
                    "--note",
                    &format!("one more fix session, on Opus: {why}"),
                    "--failed",
                    &what,
                ]);
                self.git.clean_tree();
                end = self.run.session(&task, "fix", item, true);
                last = true;
            }
            if end.result.starts_with("READY") {
                continue;
            }
            if end.stopped && self.queue.item_parked(item) {
                self.stopped_parked(item, branch);
                return Shipped::Parked;
            }
            if !end.result.is_empty() {
                self.park_item(
                    item,
                    branch,
                    &format!("the fix session says: {}", Self::said(&end.result)),
                );
                return Shipped::Parked;
            }
            if !end.cut_off() {
                self.park_item(
                    item,
                    branch,
                    "the fix session did not finish (no result line)",
                );
                return Shipped::Parked;
            }
            self.wait_out(&end);
            (fixes, last) = (0, false);
        }
    }
}
