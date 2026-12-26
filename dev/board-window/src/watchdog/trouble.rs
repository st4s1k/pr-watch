use super::clock::Clock;
use super::cure::Cure;
use super::doctor::Doctor;
use super::health::Health;
use super::lane::Lane;
use super::look::Look;
use super::releases::Releases;
use super::seen::Seen;
use super::sessions::Sessions;
use super::state::WatchState;
use crate::control::holds::{Holds, OFF_WHY};
use crate::control::runners::{LoopSessions, TESTS};
use crate::control::sessionhost::ExecSpec;
use crate::program::Program;
use crate::progress::lines::Lines;
use crate::reader::hang::{awake, hours_minutes, usually};
use crate::reader::procs::labels;
use crate::ship::short;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use std::path::Path;

const SEEN_STUCK: &str = ".watchdog-stuck";
const CLAUDE_QUIET: &str = ".watchdog-claude-quiet";
const NOT_STUCK: &str = "not stuck";
const LOGIN_FAILED: &str = "login-failed";
pub const CUT: &str = "pr-watch-release-again";
const ALWAYS: [&str; 1] = [TESTS];

pub struct Trouble;

impl Trouble {
    fn after(words: &str, then: &str) -> String {
        if then.is_empty() {
            words.to_string()
        } else {
            format!("{words}; {then}")
        }
    }

    pub fn release(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
        l: &Lane,
        k: &Look,
    ) -> bool {
        let from = l.seen(state, k.lines);
        let Some((n, line, version)) = Look::release_in(k.lines, from) else {
            return false;
        };
        l.mark(state, k.lines, n + 1);
        let what = format!("release {version} failed");
        if releases.tagged(&version) {
            state.say(&format!("watchdog: {} {what}, since released", l.name));
            return true;
        }
        let task = format!(
            "{}'s release {version} failed (\"{}\"). Find why and fix its cause; the watchdog cuts it again after you (prw-dev run release again), so do not cut it yourself",
            l.name,
            Look::said(&line).trim()
        );
        let cure = Doctor::run(clock, state, sessions, l, &what, &task);
        if matches!(cure, Cure::Again | Cure::Held) {
            l.mark(state, k.lines, n);
        }
        if cure == Cure::Held {
            return false;
        }
        let Cure::Done { words, sha } = cure else {
            return true;
        };
        if !sha.is_empty() && !crate::ship::valid_sha(&sha) {
            state.say(&format!(
                "watchdog: {} {what}: refused invalid sha ({sha})",
                l.name
            ));
            return true;
        }
        let busy = sessions.has(CUT);
        if !busy {
            let mut args = vec!["release", "again"];
            if !sha.is_empty() {
                args.push("--push");
                args.push(&sha);
            }
            let spec = ExecSpec {
                env: l.env_vars(),
                argv: Program::utility_argv(Path::new(&state.tools()), &args),
            };
            sessions.start_exec(CUT, &spec);
        }
        let then = match (busy, sha.is_empty()) {
            (true, _) => "a cut runs already".to_string(),
            (false, true) => "cut again".to_string(),
            (false, false) => format!("the doctor's {} pushed, cut again", short(&sha)),
        };
        state.say(&format!(
            "watchdog: {} {what}: {}",
            l.name,
            Trouble::after(&words, &then)
        ));
        true
    }

    pub fn down(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        l: &Lane,
        k: &Look,
        was_up: bool,
        holds: &Holds,
    ) -> bool {
        let from = l.seen(state, k.lines);
        let prev_stop = l.stop_seen(state);
        if let Some(hit) = k.stop_for(from, prev_stop).filter(|_| l.runner) {
            l.mark_stop(state, Some(hit.at));
            if let Some(n) = hit.line_idx {
                l.mark(state, k.lines, n + 1);
            }
            let word = Look::said(&hit.line).trim();
            let what = format!("stopped ({word})");
            if !state.read(LOGIN_FAILED).is_empty() {
                l.start(state, sessions, "", holds);
                state.say(&format!("watchdog: {} {what}: the login fails, no doctor; started again, it waits for the login", l.name));
                return true;
            }
            let cure = Doctor::run(
                clock,
                state,
                sessions,
                l,
                &what,
                &format!("{} stopped; its last word: \"{word}\"", l.name),
            );
            if matches!(cure, Cure::Again | Cure::Held) {
                l.mark_stop(state, prev_stop);
                if let Some(n) = hit.line_idx {
                    l.mark(state, k.lines, n);
                }
            }
            if cure == Cure::Held {
                return false;
            }
            let Cure::Done { words, sha } = cure else {
                return true;
            };
            if !sha.is_empty() && !crate::ship::valid_sha(&sha) {
                state.say(&format!(
                    "watchdog: {} {what}: refused invalid sha ({sha})",
                    l.name
                ));
                return true;
            }
            l.start(state, sessions, &sha, holds);
            let first = if sha.is_empty() {
                String::new()
            } else {
                format!(", {} first", short(&sha))
            };
            state.say(&format!(
                "watchdog: {} {what}: {}",
                l.name,
                Trouble::after(&words, &format!("started again{first}"))
            ));
            return true;
        }
        let off = holds
            .waiting
            .get(LoopSessions::key_of(l.tmux))
            .is_some_and(|why| why == OFF_WHY);
        if (!was_up && !ALWAYS.contains(&l.tmux)) || off || (l.runner && k.ended_for()) {
            return false;
        }
        let last = k
            .lines
            .last()
            .map(|line| format!(" (last: {})", Look::said(line).trim()))
            .unwrap_or_default();
        let what = Look::outside(k.lines)
            .unwrap_or_else(|| format!("stopped with no word of its own{last}"));
        if Doctor::one_more(clock, state, l, &what) {
            l.start(state, sessions, "", holds);
            state.say(&format!("watchdog: {} {what}: started it again", l.name));
        }
        true
    }

    pub fn forget(state: &dyn WatchState, key: &str) {
        let kept = state.read(SEEN_STUCK).replacen(&format!("{key}\n"), "", 1);
        state.write(SEEN_STUCK, &kept);
    }

    pub fn claude_silent(
        state: &dyn WatchState,
        health: &dyn Health,
        key: &str,
        quiet: Timestamp,
        what: &str,
    ) -> bool {
        let said = state.read(CLAUDE_QUIET);
        if !health
            .claude_at()
            .is_some_and(|at| at <= quiet.as_millisecond().to_f64().unwrap_or_default() / 1000.0)
        {
            if !said.is_empty() {
                state.write(CLAUDE_QUIET, "");
            }
            return false;
        }
        if said.trim() != key {
            state.write(CLAUDE_QUIET, &format!("{key}\n"));
            state.say(&format!(
                "watchdog: no session is answering, waiting ({what})"
            ));
        }
        true
    }

    fn safe_sha(sha: &str) -> &str {
        if crate::ship::valid_sha(sha) {
            sha
        } else {
            ""
        }
    }

    fn end_stuck_agy(
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        l: &Lane,
        k: &Look,
        stage: &str,
    ) -> bool {
        if !matches!(stage, "Build" | "triage" | "Fix" | "Check") {
            return false;
        }
        let named = labels(k.table);
        let agy = lazy_regex::regex!(r"(?:^|/)agy -p ");
        let Some(session) = k.table.iter().find(|p| {
            k.tree.contains(&p.pid) && named.contains_key(&p.ppid) && agy.is_match(&p.command)
        }) else {
            return false;
        };
        sessions.end(&session.pid);
        state.say(&format!(
            "watchdog: {} {stage} Antigravity session stuck: ended, it goes on with the next source",
            l.name
        ));
        true
    }

    pub fn stuck(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
        health: &dyn Health,
        l: &Lane,
        k: &Look,
    ) -> bool {
        let Some(s) = k.stuck_in(l) else { return false };
        let key = format!("{} {} {}", l.key, s.stage, s.id);
        if state.read(SEEN_STUCK).lines().any(|had| had == key) {
            return false;
        }
        if Self::end_stuck_agy(state, sessions, l, k, s.stage) {
            return true;
        }
        let quiet = k
            .life_of(&s)
            .filter(|life| *life > s.since)
            .unwrap_or(s.since);
        if Trouble::claude_silent(
            state,
            health,
            &key,
            quiet,
            &format!("{} {}", l.name, s.stage),
        ) {
            return false;
        }
        let had: Vec<String> = state
            .read(SEEN_STUCK)
            .lines()
            .filter(|line| !line.is_empty())
            .map(String::from)
            .collect();
        let kept = Self::join_lines(&had[had.len().saturating_sub(20)..], &key);
        state.write(SEEN_STUCK, &kept);
        let ran = |at: &Look| hours_minutes(awake(s.since, at.now, at.asleep));
        let what = format!("{} stuck {} ({})", s.stage, ran(k), usually(s.usual));
        let lock = if k.lock.is_empty() {
            String::new()
        } else {
            format!("The ship lock (state/.ship.lock) is held by {}.\n", k.lock)
        };
        let task = format!(
            "{name}'s {stage} is stuck: it runs {} awake ({}), no new line or step from it since {}. Its processes (pid · running for · command):\n{}\n{lock}\
             Find the hung one and end it (kill <pid>); still stuck after you, the watchdog restarts {name} (a build being shipped ships first: nothing is lost)",
            ran(k),
            usually(s.usual),
            Lines::hm(quiet),
            k.procs().join("\n"),
            name = l.name,
            stage = s.stage
        );
        let cure = Doctor::run(clock, state, sessions, l, &what, &task);
        if matches!(cure, Cure::Again | Cure::Held) {
            Trouble::forget(state, &key);
        }
        if cure == Cure::Held {
            return false;
        }
        let Cure::Done { words, sha } = cure else {
            return true;
        };
        let now = Seen::now(clock, state, sessions, releases, health);
        let later = Look::at(state, releases, health, l, &now);
        let same = later
            .stuck_in(l)
            .is_some_and(|again| again.stage == s.stage && again.id == s.id);
        let healthy = words.contains(NOT_STUCK) && sha.is_empty();
        if healthy {
            Doctor::give_back(state, l);
        }
        let still = same && !healthy;
        if still {
            let first = if sha.is_empty() { &s.sha } else { &sha };
            l.restart(state, sessions, Self::safe_sha(first));
        } else if !same {
            Trouble::forget(state, &key);
        }
        let then = if still {
            format!("{} restarted", l.name)
        } else {
            String::new()
        };
        state.say(&format!(
            "watchdog: {} {} unstuck (it ran {}): {}",
            l.name,
            s.stage,
            ran(&later),
            Trouble::after(&words, &then)
        ));
        true
    }

    fn join_lines(lines: &[String], last: &String) -> String {
        lines
            .iter()
            .chain([last])
            .fold(String::new(), |mut out, line| {
                out.push_str(line);
                out.push('\n');
                out
            })
    }
}
