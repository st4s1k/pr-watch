use super::clock::Clock;
use super::cure::Cure;
use super::daily::Daily;
use super::lane::Lane;
use super::sessions::Sessions;
use super::state::WatchState;
use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use crate::reader::doctors::{recent_tries, tries_in, MOST};
use crate::session::limitwait::{LimitWait, LIMIT_WAIT};

const LEFT: &str = "left";
const LIMIT_UNTIL: &str = ".doctor-limit-until";

pub struct Doctor;

impl Doctor {
    fn tries_text(times: &[i64]) -> String {
        times
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn one_more(clock: &dyn Clock, state: &dyn WatchState, lane: &Lane, what: &str) -> bool {
        let now = clock.seconds();
        let mark = state.lane_mark(lane.key, "tries");
        let mut tries = tries_in(&mark);
        if recent_tries(&mark, now).len() >= MOST {
            if Doctor::said_left(state, lane) {
                return false;
            }
            state.set_lane_mark(lane.key, LEFT, &now.to_string());
            state.say(&format!(
                "watchdog: {} {what}: left for the maintainer (the {}th in 12 h)",
                lane.name,
                MOST + 1
            ));
            return false;
        }
        Doctor::back_again(state, lane);
        tries.push(now);
        state.set_lane_mark(lane.key, "tries", &Doctor::tries_text(&tries));
        true
    }

    fn said_left(state: &dyn WatchState, lane: &Lane) -> bool {
        !state.lane_mark(lane.key, LEFT).trim().is_empty()
    }

    pub fn back_again(state: &dyn WatchState, lane: &Lane) {
        if Doctor::said_left(state, lane) {
            state.set_lane_mark(lane.key, LEFT, "");
        }
    }

    pub fn give_back(state: &dyn WatchState, lane: &Lane) {
        let mut kept = tries_in(&state.lane_mark(lane.key, "tries"));
        kept.pop();
        state.set_lane_mark(lane.key, "tries", &Doctor::tries_text(&kept));
    }

    pub fn prompt(t: &str, log: &str, said: &str, tail: &[String]) -> String {
        let home = DevHome::of(t);
        let home = home.display();
        format!(
            "Trouble in pr-watch's development flow: {said}. The log ({log}), its last 40 lines:\n{}\n\nYou are a fresh pr-watch \
             session started by the runners' watchdog. Nobody is watching: the maintainer wants the flow to go on by itself \
             (charter.md above). Read \
             {t}/../docs/development/dev-tools.md, the commands' code ({t}/board-window/src/) and BUILDING.md's Rules for building, \
             then find why and settle it the way the maintainer would. Follow skills-prw/prw-diagnose/SKILL.md: failing command \
             first, root cause in code, test the shared assumption after two failed fixes. You may: end a hung process (kill <pid>); rebase a \
             built commit onto main in ../pr-watch-work/fix (keep both sides' intent; where both changed the same words for the \
             same reason keep main's; CHANGELOG.md: the item's '### ' section under '## Unreleased'); run tests only in \
             ../pr-watch-work/fix (TEST_JOBS=4, foreground; ../pr-watch-work/test belongs to the tests job, which tests each \
             release by itself); fix the item's code or a test in ../pr-watch-work/fix and amend; ship a commit whose scripts \
             parse with '{t}/{PROGRAM} run push <sha>' (the tests job tests its release); take an item out of the queue with \
             '{t}/{PROGRAM} run park <sha or -> <why> [title]' when it cannot be settled tonight. A test that fails in the \
             suite but passes 3 of 3 alone is a flake: it does not block, name it. Fix the cause where it lies, so it fixes \
             itself next time: a fault in PR Watch's scripts as an S · bug item for the bug runner (its text in \
             {home}/sessions/doctor-<name>.item: its bold title, then *(S · bug)*, then what went wrong; then run \
             {t}/{PROGRAM} run queue-add --force {home}/sessions/doctor-<name>.item); a fault in the tools (the \
             runners, the watchdog, the dev board) as a tools item the same way, with --lane tools ({t}/{PROGRAM} run queue-add \
             --force --lane tools {home}/sessions/doctor-<name>.item: its bold title first, then *(S · bug)*, then \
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

    fn limit_held(clock: &dyn Clock, state: &dyn WatchState) -> bool {
        state
            .read(LIMIT_UNTIL)
            .trim()
            .parse::<i64>()
            .is_ok_and(|until| clock.seconds() < until)
    }

    fn words_of(result: &str) -> &str {
        result.split_once(" · ").map_or(result, |(_, words)| words)
    }

    pub fn run(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        lane: &Lane,
        what: &str,
        said: &str,
    ) -> Cure {
        if Daily::paused(state, "doctor") || Doctor::limit_held(clock, state) {
            return Cure::Held;
        }
        if !Doctor::one_more(clock, state, lane, what) {
            return Cure::Left;
        }
        let trouble = format!("watchdog: {} {what}", lane.name);
        state.say(&format!("{trouble}: a doctor session is on it"));
        let (lines, tools) = (state.lines(), state.tools());
        let tail = &lines[lines.len().saturating_sub(40)..];
        let end = sessions.session(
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
        if state.stopped() {
            return Cure::Stopped;
        }
        if end.result.starts_with("READY") {
            let raw = end
                .result
                .split(' ')
                .nth(1)
                .filter(|sha| *sha != "-")
                .unwrap_or("");
            if !raw.is_empty() && !crate::ship::valid_sha(raw) {
                state.say(&format!(
                    "{trouble}: left for the maintainer (invalid sha from doctor: {raw})"
                ));
                return Cure::Left;
            }
            return Cure::Done {
                words: Doctor::words_of(&end.result).to_string(),
                sha: raw.to_string(),
            };
        }
        if end.limited {
            let wait = if end.limit_wait.seconds <= LIMIT_WAIT {
                end.limit_wait
            } else {
                LimitWait::none()
            };
            state.say(&format!(
                "{trouble}: the usage limit stopped the doctor: {}",
                wait.again
            ));
            Doctor::give_back(state, lane);
            let until = clock.seconds() + wait.seconds.cast_signed();
            state.write(LIMIT_UNTIL, &until.to_string());
            return Cure::Again;
        }
        if end.cutoff.login {
            state.say(&format!(
                "{trouble}: the login failed in the doctor: again once it works"
            ));
            Doctor::give_back(state, lane);
            return Cure::Again;
        }
        state.say(&format!(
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
