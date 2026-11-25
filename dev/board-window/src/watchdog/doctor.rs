// One doctor session for one trouble of one lane (the maintainer, 2026-10-08: "fixing is your responsibility, or rather
// orchestrators responisiblity, the main runner"): at most 3 in 12 h per lane, no usage gate. The account's limit is no try:
// the doctor comes again once it resets, at most 30 min later. Nor is a login failure: the lanes wait for the login. Its task
// names what went wrong, the log's end and what it may do; it fixes the cause where it lies (PR Watch's scripts as an S · bug
// item, the tools as a tools item). Each step is one queue.log line: "watchdog: <lane> <what went wrong>: <what the doctor
// did>". Pure: the world comes in. Twin of runner/ts/doctor.ts, which is gone.
use super::cure::Cure;
use super::daily::Daily;
use super::lane::Lane;
use super::WatchWorld;
use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use crate::reader::doctors::{recent_tries, tries_in, MOST};
use crate::session::limitwait::{LimitWait, LIMIT_WAIT};

/// One doctor session for one trouble of one lane
pub struct Doctor;

impl Doctor {
    /// The lane's tries, one time a line
    fn tries_text(times: &[i64]) -> String {
        times
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// One more try for the lane: false (said, left for the maintainer) when it had 3 in the last 12 h
    pub fn one_more(w: &mut dyn WatchWorld, lane: &Lane, what: &str) -> bool {
        let now = w.seconds();
        let mark = w.lane_mark(lane.key, "tries");
        let mut tries = tries_in(&mark);
        if recent_tries(&mark, now).len() >= MOST {
            w.say(&format!(
                "watchdog: {} {what}: left for the maintainer (the {}th in 12 h)",
                lane.name,
                MOST + 1
            ));
            return false;
        }
        tries.push(now);
        w.set_lane_mark(lane.key, "tries", &Doctor::tries_text(&tries));
        true
    }

    /// The try a doctor that could not do its work gives back
    pub fn give_back(w: &mut dyn WatchWorld, lane: &Lane) {
        let mut kept = tries_in(&w.lane_mark(lane.key, "tries"));
        kept.pop();
        w.set_lane_mark(lane.key, "tries", &Doctor::tries_text(&kept));
    }

    /// The doctor's task: what went wrong (`said`), the log's last 40 lines, what it may do and its one last line
    pub fn prompt(t: &str, log: &str, said: &str, tail: &[String]) -> String {
        let home = DevHome::of(t);
        let home = home.display();
        format!(
            "Trouble in pr-watch's development flow: {said}. The log ({log}), its last 40 lines:\n{}\n\nYou are a fresh pr-watch \
             session started by the runners' watchdog. Nobody is watching: the maintainer wants the flow to go on by itself \
             (\"I want to be out of the loop if possible\"; charter.md above). Read \
             {t}/../docs/development/dev-tools.md, the commands' code ({t}/board-window/src/) and BUILDING.md's Rules for building, \
             then find why and settle it the way the maintainer would. You may: end a hung process (kill <pid>); rebase a \
             built commit onto main in ../pr-watch-work/fix (keep both sides' intent; where both changed the same words for the \
             same reason keep main's; CHANGELOG.md: the item's '### ' section under '## Unreleased'); run tests only in \
             ../pr-watch-work/fix (TEST_JOBS=4, foreground; ../pr-watch-work/test belongs to the tests job, which tests each \
             release by itself); fix the item's code or a test in ../pr-watch-work/fix and amend; ship a commit whose scripts \
             parse with '{t}/{PROGRAM} run push <sha>' (the tests job tests its release); take an item out of the queue with \
             '{t}/{PROGRAM} run park <sha or -> <why> [title]' when it cannot be settled tonight. A test that fails in the \
             suite but passes 3 of 3 alone is a flake: it does not block, name it. Fix the cause where it lies, so it fixes \
             itself next time: a fault in PR Watch's scripts as an S · bug item for the bug runner (its text in \
             {home}/sessions/doctor-<name>.item: its bold title, then *(S · bug)*, then what went wrong; then run \
             {t}/{PROGRAM} run queue-add --force doctor-<name> {home}/sessions/doctor-<name>.item); a fault in the tools (the \
             runners, the watchdog, the dev board) as a tools item the same way, with --lane tools ({t}/{PROGRAM} run queue-add \
             --force --lane tools doctor-<name> {home}/sessions/doctor-<name>.item: its bold title first, then *(S · bug)*, then \
             what went wrong; it lands in the tools' queue folder at its place by the rule; never edit BUILDING.md yourself). Never edit the \
             tools' scripts yourself, never push to main any other way, never force-push, never touch the installed app, \
             its LaunchAgent, \
             real GitHub (beyond main through the runner) or ../pr-watch-work/dev; do not start a runner or a loop (the watchdog \
             does). Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of a \
             built item, rebased onto main, to ship first> doctor · <what you did>, or READY - doctor · <what you did>, or \
             FAILED doctor · <why, for the maintainer>.",
            tail.join("\n")
        )
    }

    /// The doctor's words after "doctor · " in its result line
    fn words_of(result: &str) -> &str {
        result.split_once(" · ").map_or(result, |(_, words)| words)
    }

    /// One doctor for `lane`'s `what` (`said`: the task's first words); its try counted unless the usage limit or the login stopped it.
    /// Doctors paused by you: no session, no try and no word. The caller puts its mark back and goes on to the next lane, so
    /// the look after Resume starts it and no other lane waits for it
    pub fn run(w: &mut dyn WatchWorld, lane: &Lane, what: &str, said: &str) -> Cure {
        if Daily::paused(w, "doctor") {
            return Cure::Held;
        }
        if !Doctor::one_more(w, lane, what) {
            return Cure::Left;
        }
        let trouble = format!("watchdog: {} {what}", lane.name);
        w.say(&format!("{trouble}: a doctor session is on it"));
        let (lines, tools) = (w.lines(), w.tools());
        let tail = &lines[lines.len().saturating_sub(40)..];
        let end = w.session(
            &Doctor::prompt(
                &tools,
                &DevHome::of(&tools)
                    .join("state/queue.log")
                    .display()
                    .to_string(),
                said,
                tail,
            ),
            "doctor",
        );
        if w.stopped() {
            return Cure::Stopped; // stopped meanwhile: nothing starts again
        }
        if end.result.starts_with("READY") {
            let sha = end
                .result
                .split(' ')
                .nth(1)
                .filter(|sha| *sha != "-")
                .unwrap_or("");
            return Cure::Done {
                words: Doctor::words_of(&end.result).to_string(),
                sha: sha.to_string(),
            };
        }
        if end.limited {
            // the account's limit: not a try, again once it resets, at most 30 min later: the watchdog looks at no lane while it naps
            let wait = if end.limit_wait.seconds <= LIMIT_WAIT {
                end.limit_wait
            } else {
                LimitWait::none()
            };
            w.say(&format!(
                "{trouble}: the usage limit stopped the doctor: {}",
                wait.again
            ));
            Doctor::give_back(w, lane);
            w.nap(wait.seconds);
            return Cure::Again;
        }
        if end.login {
            w.say(&format!(
                "{trouble}: the login failed in the doctor: again once it works"
            )); // the next doctor waits for it
            Doctor::give_back(w, lane);
            return Cure::Again;
        }
        w.say(&format!(
            "{trouble}: left for the maintainer ({})",
            if end.result.is_empty() {
                "no result line"
            } else {
                &end.result
            }
        ));
        Cure::Left
    }
}
