// A tools item from built to landed or parked (it was runner/ts/toolsland.ts; `prw-dev run tools-land`, `ToolsLand::main`). The tools are
// the pr-watch repo's dev/ (the maintainer, 2026-10-13: "I want to be able to continue development from any github host or
// machine, so pr-watch-tools has to become part of the repo"): an item builds in its own worktree of the repo,
// ../pr-watch-work/tools, on a branch from main as GitHub has it (origin/main). The runner's own check (`prw-dev run check`, never
// the session's word) on a clean worktree, rebased on a main that moved (no new check after a passed one when main gained only
// words or pr-watch's own files); one fix session when it fails; then under the land lock (Stop now lets it finish) the item's
// commit pushed to main under the ship lock the other runners push with. A change only under dev/ makes no release. Its file
// in the queue folder moves to done/tools/ after the push (a part built: its new text replaces the file). Then the clone takes
// it: a fast-forward of the live folder, which waits while the clone is off main, has commits of its own or edits in the way;
// runner files changed: the runners restart. A clash with main goes to one short session (ship/rebase.rs; one in the board's version line alone settles
// itself first: versionclash.rs). Still failing, a clash the session did not settle or a session that asks: its file moves to
// parked/tools/ (main never moves), its branch kept for a look. Each stage goes to state/tools-flight.json, for the devboard's Tools In flight. The world comes in as a `LandWorld`;
// the real one is world.rs. The tools loop (loops/tools.rs) calls `ToolsLand::land`, `ToolsLand::park_item` and `ToolsLand::settle_live` in its own process.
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

pub const CUT_WAIT: u64 = 1800; // seconds before the check again after the network cut a fix session
pub const NAMED: usize = 5; // the files a reason names, at most

/// Landed: a change to the runner's own files (its prompts, its charter) restarts the runners after their items. Paths
/// from the tools root. A change under board-window/ alone restarts none here: the tools loop sees its own program change
/// between two items (its code stamp, loops/toolsworld.rs)
pub static RUNNER_FILES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^runner/").expect("a fixed pattern"));

/// Words only, never code: main gaining only these after a passed check lands with no new check (the pr-watch-dev session,
/// 2026-10-08: one item checked five times in 14 min, each time a queue or spec commit landed on main). The world names only
/// the tools' own files, so pr-watch's own commits never ask for a new check
pub static NOTES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(work\.md$|specs/|mockups/|memory/|runner/charter\.md$)")
        .expect("a fixed pattern")
});

/// What a landing needs of the world: the item's worktree and its git, the check, the two locks, the queue folder, one fix
/// session, the clone, the dev chat and the restart (twin of `LandWorld` and `ClashWorld` in node)
pub trait LandWorld {
    /// The tools root in the live folder: the clone's dev/
    fn t(&self) -> String;
    /// The item's worktree: ../pr-watch-work/tools
    fn wt(&self) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    /// tools-flight <args>: the devboard's Tools In flight
    fn flight(&mut self, args: &[&str]);
    /// One Claude session in the worktree; `retry`: on Opus, high
    fn session(&mut self, task: &str, label: &str, item: &str, retry: bool) -> End;
    /// "" when none
    fn read(&mut self, path: &str) -> String;
    /// The sha checked out there
    fn head(&mut self, dir: &str) -> String;
    /// git fetch origin: main as GitHub has it
    fn fetch(&mut self);
    /// The worktree's branch, "" when none
    fn branch_now(&mut self) -> String;
    /// The worktree on `branch`, made at its HEAD
    fn checkout_branch(&mut self, branch: &str);
    /// The worktree's files changed or new
    fn dirty(&mut self) -> Vec<String>;
    /// Its commits after main, 0 when it has none or is not there
    fn ahead(&mut self, branch: &str) -> u64;
    /// The page test files its HEAD adds or changes from main
    fn page_tests(&mut self) -> Vec<String>;
    /// main (as last fetched) is under the worktree's HEAD
    fn on_main(&mut self) -> bool;
    /// The worktree's own `prw-dev run check --no-update`, its output in `log`
    fn check(&mut self, log: &str) -> bool;
    /// The land lock held
    fn hold(&mut self);
    fn let_go(&mut self);
    /// The ship lock, the one every runner pushes under
    fn hold_ship(&mut self);
    fn let_go_ship(&mut self);
    /// The worktree's last commit message
    fn message(&mut self) -> String;
    /// The worktree's last commit amended with this message
    fn reword(&mut self, message: &str);
    /// The worktree's HEAD pushed to main; false when it could not
    fn push(&mut self) -> bool;
    /// The item's file in the queue folder, "" when it is not there
    fn item_path(&mut self, item: &str) -> String;
    /// Where a build writes its item's whole new text (a part built)
    fn part_path(&mut self, item: &str) -> String;
    /// The item is in parked/ (its park ended the session)
    fn item_parked(&mut self, item: &str) -> bool {
        let _ = item;
        false
    }
    /// That file removed
    fn drop_part(&mut self, item: &str);
    /// The item's text in the queue folder, "" when it is not there
    fn item_text(&mut self, item: &str) -> String;
    /// The item's file moved to done/ on the `queue` branch; false when it could not (said in queue.log)
    fn queue_done(&mut self, item: &str, sha: &str) -> bool;
    /// The item's file replaced by `file`'s text: a part built, with its commit
    fn queue_part(&mut self, item: &str, file: &str, sha: &str) -> bool;
    /// The item's file kept in parked/tools/ with `why`
    fn queue_parked(&mut self, item: &str, why: &str) -> bool;
    /// The tools' files the worktree's HEAD changes from `sha`, a file moved: both its names; none when git fails
    fn changed_since(&mut self, sha: &str) -> Option<Vec<String>>;
    /// The worktree gone, and `branch` with it when named
    fn drop_tree(&mut self, branch: &str);
    /// The worktree as its branch's last commit: a fix cut short left it half done
    fn clean_tree(&mut self);
    /// A rebase there given up, what it has uncommitted committed on its branch
    fn keep_left(&mut self);
    fn delete_branch(&mut self, branch: &str);
    /// The live folder fast-forwarded to main, when nothing is in the way
    fn take_main(&mut self) -> Taken;
    /// state/live-wait.json written: its since (HH:MM), kept while it waits, and whether pr-watch-dev heard this why already
    fn clone_waits(&mut self, why: &str, behind: u64) -> (String, bool);
    /// This why heard by pr-watch-dev
    fn clone_told(&mut self);
    /// state/live-wait.json removed: the clone has main
    fn clone_free(&mut self);
    /// The line sent to the pr-watch-dev session; false when it did not go
    fn tell_dev(&mut self, line: &str) -> bool;
    /// The restart, each runner after its item: its line (who restarts, who stays stopped)
    fn restart(&mut self) -> String;
    /// A runner still waits to restart (state/.restart-*)
    fn restarting(&mut self) -> bool;
    /// The worktree's rebase on main begun: none when it finished; else the files in conflict, the rebase stopped there
    fn rebase_on_main(&mut self) -> Option<Vec<String>>;
    /// A file in conflict: its text before the item's commit, on main (with the item's commits so far), in the item's commit;
    /// "" for none
    fn stages(&mut self, path: &str) -> [String; 3];
    /// The three merged as git would; none: they clash
    fn merge(&mut self, base: &str, main: &str, item: &str) -> Option<String>;
    /// `path` written so, the rebase gone on: as `rebase_on_main`
    fn settle(&mut self, path: &str, text: &str) -> Option<Vec<String>>;
    /// The stopped rebase given up
    fn give_up(&mut self);
    /// The worktree's clash with main settled by the short session the other lanes use (ship/rebase.rs's Rebase::fix), its branch moved to the result; else the worktree stays on the branch and the last session's end says why
    fn settle_clash(&mut self, branch: &str) -> Result<(), End>;
}

pub struct ToolsLand;

impl ToolsLand {
    /// The words after `tools-land`, for the help and a wrong call
    pub const ARGS: &'static str = "land <item> <branch> | park <item> <branch> <why> | settle";

    /// `prw-dev run tools-land <land|park|settle>`: the tools runner's check, landing, park and the clone's take of main, by
    /// hand. Exit 0 when done, parked too; 2 for a wrong call. The runner is the tools runner, whatever started it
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

    /// The one fix session's task, word for word as the bash said it
    pub fn fix_prompt(t: &str, wt: &str, item: &str, branch: &str, why: &str, log: &str) -> String {
        format!(
            "You are the tools runner's fix session; nobody is watching. The item \"{item}\" of the \
             pr-watch dev tools' queue was built and committed in {wt} (branch {branch}), and the runner's own check failed \
             there: {why} (its output: {log}). In {wt} only: find why, fix it the way the build would have (the house rules \
             of {t}/runner/prompt-tools.md apply), run again only the parts that failed (`$HOME/.cargo/bin/cargo run -q --release --manifest-path board-window/Cargo.toml --bin prw-dev -- run check --no-update <those parts>`, foreground); for window, only the failing tests: `$HOME/.cargo/bin/cargo nextest run --manifest-path board-window/Cargo.toml <test name>`, never the whole window suite: the runner's check runs it again after you; and \
             commit everything (amend, or one more commit; keep the first commit's message). \
             Leave the worktree clean. Never touch {t} itself (the live folder: the running runners and the \
             dev board read it), its state/ or sessions/; never start, stop or signal a runner or a tmux session; never push, \
             never merge into main. Never end your reply while something of yours runs. End with exactly one last line: READY \
             <full sha of the branch's top commit> fix, or PARKED <why, in one line, for the maintainer>."
        )
    }

    /// What a session's result line says after its first word ("PARKED the look is not settled": the look is not settled)
    fn said(result: &str) -> &str {
        result.split_once(' ').map_or(result, |(_, rest)| rest)
    }

    /// The check's output: its last line (passed)
    pub fn last_line(log: &str) -> String {
        log.lines().last().unwrap_or("").to_string()
    }

    /// The first files a reason names, a space between them
    fn named(files: &[String]) -> String {
        files
            .iter()
            .take(NAMED)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The branch, rebased on main when main moved, passes the check in its worktree. `passed`: the commit that passed the check
    /// before, "" when none: only words changed since then, no new check (git failed: checked)
    pub fn verify(
        w: &mut dyn LandWorld,
        branch: &str,
        log: &str,
        passed: &str,
    ) -> Result<(), CheckFailed> {
        if w.branch_now() != branch {
            w.checkout_branch(branch); // the session's top commit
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
        let mut settled = false; // a clash settled by a session: only the check catches a wrong merge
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
                            "its result is not on main" // it said ready, Rebase::fix found the commit not on main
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
                    }); // a cut waits, as the fix session does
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
        if w.check(log) {
            let last = Self::last_line(&w.read(log));
            w.say(&format!("  check passed ({last})"));
            return Ok(());
        }
        let parts = format!("({})", CheckFailed::checks(&w.read(log)));
        w.say(&format!("  check failed: {parts}"));
        CheckFailed::because(format!("the check failed {parts}"))
    }

    /// The worktree's HEAD pushed to main under the ship lock: true; false when main moved meanwhile (its HEAD is no fast-forward
    /// of main any more: rebase and check again). GitHub not reachable (VPN off, an outage): the push waits for it, 1, 2, 4, 8,
    /// then every 10 min, as the other runners' pushes (ship/push.rs)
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

    /// The checked item lands: pushed to main. The item's sha on main, "" when main moved meanwhile (rebase and check again)
    pub fn land_main(w: &mut dyn LandWorld) -> String {
        let wt = w.wt();
        let sha = short(&w.head(&wt));
        if Self::push_tools(w) {
            sha
        } else {
            String::new()
        }
    }

    /// A part built: the last commit's subject and body set from the build's new item text (partsubject.rs); a rerun changes nothing
    pub fn name_part(w: &mut dyn LandWorld, item: &str) {
        let path = w.part_path(item);
        let md = w.read(&path);
        if let Some(message) = partsubject::PartSubject::part_message(&w.message(), &md) {
            w.reword(&message);
        }
    }

    /// The pushed item leaves the queue folder: its file to done/ with its commit, or (a part built: the build wrote the new text
    /// to its part file) replaced by that text. No part file and two or more parts left: it stays queued. A save that fails is
    /// said, never a stop: the item is picked again
    pub fn queue_after(w: &mut dyn LandWorld, item: &str, sha: &str) {
        let part = w.part_path(item);
        let replaced = !w.read(&part).is_empty();
        if !replaced && Parts::not_last(&w.item_text(item)) {
            w.say(&format!(
                "  \"{item}\" has parts left and its build wrote no part text: it stays queued"
            )); // not the last part
            return w.drop_part(item);
        }
        let took = if replaced {
            w.queue_part(item, &part, sha)
        } else {
            w.queue_done(item, sha)
        };
        w.drop_part(item);
        if !took {
            w.say(&format!(
                "  the queue folder did not take \"{item}\" (see queue.log): it stays queued"
            ));
        }
    }

    /// What waits before a landed item is live: runner files, every runner's restart after its item (in a tmux session of its own,
    /// so this runner never waits on itself); none marked (none runs, or each one that runs was stopped by you): live at once, a
    /// runner started later runs the new files. Else nothing (the maintainer, 2026-10-07: the board is loaded from its folder, and
    /// Claude Code reloads it when its files change). `flight`: the words that say done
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

    /// The live folder takes main, and state/live-wait.json says why when it cannot ("Clone waits: <why> · N behind · since
    /// 14:23"); pr-watch-dev hears a new why once. The dev checkout fell 111 commits behind unseen, 2026-10-22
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

    /// A landed item: the live folder takes main now, or waits for it (the item stays Live, why in its note)
    pub fn goes_live(w: &mut dyn LandWorld) {
        let live = Self::take_now(w);
        if live.waits.is_empty() {
            return Self::after_live(w, &live.moved, &["done"]);
        }
        w.say(&format!("  the clone takes it later: {}", live.waits));
        w.flight(&["live", "--note", &format!("waits: {}", live.waits)]);
    }

    /// At each pass: the live folder takes main once nothing is in the way any more (an item waiting for it goes live; the tools'
    /// files from another Mac come in too, and runner files among them restart the runners); an item that waited for the restart
    /// is live once no runner waits to restart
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

    /// The item parked with `why`: its file in the queue folder moves to parked/tools/ on the `queue` branch (main never moves);
    /// an item with no file is only said. Its branch kept for a look (what the session left uncommitted committed on it first),
    /// the worktree gone
    pub fn park_item(w: &mut dyn LandWorld, item: &str, branch: &str, why: &str) {
        w.keep_left();
        w.drop_tree("");
        let kept = w.ahead(branch) != 0;
        if !kept {
            w.delete_branch(branch); // nothing on it to look at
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

    /// The runner's own check, one fix session when it fails (a fix that fails or does not make it pass gets one more, on Opus,
    /// high, unless it ran on Opus), then the landing; else parked
    pub fn land(w: &mut dyn LandWorld, item: &str, branch: &str) {
        let (t, wt) = (w.t(), w.wt());
        let log = format!(
            "{}/sessions/tools-check-{}.log",
            DevHome::of(&t).display(),
            branch.strip_prefix("tools/").unwrap_or(branch)
        );
        let (mut fixes, mut last, mut passed) = (0, false, String::new()); // last: the fix session that ran was the last to try (an Opus one)
        loop {
            w.flight(&["check", "--note", "the runner's own check"]);
            let Err(CheckFailed { why, clash }) = Self::verify(w, branch, &log, &passed) else {
                Self::name_part(w, item);
                passed = w.head(&wt);
                w.flight(&["merge", "--note", "onto main, pushed"]);
                w.hold();
                let sha = Self::land_main(w);
                if sha.is_empty() {
                    w.let_go(); // main moved meanwhile: rebased, checked again unless only words
                    continue;
                }
                w.say(&format!("  pushed {sha} to main"));
                Self::queue_after(w, item, &sha);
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
            let retry = fixes >= 1; // the first fix did not make it pass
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
                w.keep_left();
                w.drop_tree("");
                if w.ahead(branch) == 0 {
                    w.delete_branch(branch);
                }
                w.drop_part(item);
                w.flight(&["clear"]);
                w.say(&format!("  \"{item}\" fix session stopped: not landed"));
                return;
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
            w.say(&if end.limited {
                format!(
                    "  the usage limit stopped the fix session: the check {}",
                    end.limit_wait.again
                )
            } else if end.credit {
                "  the API credit ran out in the fix session: the check again in 30 min".to_string()
            } else if end.login {
                "  the fix session was cut off (the login): the check again once it works"
                    .to_string() // the login wait holds its start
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
            (fixes, last) = (0, false);
        }
    }
}
