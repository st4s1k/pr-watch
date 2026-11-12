// The daily docs sweep's session (the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date,
// images docs etc"): once a day the watchdog starts one short session in its own tmux session (pr-watch-docs-sweep) that reads what
// shipped since the last sweep (CHANGELOG.md, the releases' items) and checks the pages those touch; once a week every page. Each page
// that no longer matches the app becomes one S · docs item (mod.rs's queue, after the session); only the dev pages of DEV_PAGES are
// swept (the maintainer, 2026-10-27), their item in the tools lane; the session changes nothing itself. No release since the last
// sweep: no session. A session that did not end READY: the next sweep starts from the same release again. state/.docswept (when the
// last one began), state/.docswept-all (the last that read every page). The twin of what runner/ts/docsweep.ts's `docsDay` and
// docsweepworld.mjs were; the watchdog's look is `docs_look` in watchdog/daily.rs. `docs_day` takes the world as a `SweepWorld`; the real
// one is below.
use super::item::DEV_PAGES;
use crate::bundle::{run_line, PROGRAM};
use crate::cmds::files::age_of;
use crate::cmds::told::printed;
use crate::control::Tmux;
use crate::queue::Queue;
use crate::session::cmd::start as session;
use crate::session::world::{Flags, Real as Session};
use crate::session::{Opts, World as _};
use serde_json::Value;
use std::fs;
use std::path::Path;

pub const DAY: u64 = 24 * 3600; // seconds between two sweeps
pub const WEEK: u64 = 7 * DAY; // seconds between two sweeps of every page
pub const DOCS_SWEEP: &str = "pr-watch-docs-sweep"; // the tmux session of the docs sweep

/// The newest release at the last sweep and now ("" none)
#[derive(Default, Debug, PartialEq)]
pub struct Releases {
    pub from: String,
    pub upto: String,
}

/// What a sweep needs of the world
pub trait SweepWorld {
    /// The tools root
    fn tools(&self) -> String;
    /// The pr-watch clone
    fn repo(&self) -> String;
    /// Seconds since the last sweep began (state/.docswept); none: never
    fn swept_ago(&mut self) -> Option<u64>;
    /// Since the last one of every page (state/.docswept-all); none: never
    fn all_ago(&mut self) -> Option<u64>;
    /// It began now; of every page: state/.docswept-all too
    fn swept(&mut self, all: bool);
    /// docsweep begin: state/docsweep.json afresh
    fn begin(&mut self) -> Releases;
    /// docsweep queue: one item for the pages that drifted; what it did
    fn queue(&mut self, finished: bool) -> String;
    /// One Claude session in the clone: its result line ("" when none)
    fn session(&mut self, task: &str, label: &str) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
}

/// The sweep's task: every page, or the ones the releases after `r.from` touched. The pages it reads, from the repo root; under dev/
/// only the named ones (the maintainer, 2026-10-27)
pub fn sweep_prompt(t: &str, repo: &str, all: bool, r: &Releases) -> String {
    let pages = format!(
        "README.md; docs/ (each README.md); {}; the tour's stops (dashboard/ui/tourchapters/tourchapters.js, its \
TOUR); each skill's step gists and its \"How it works\" text, where a skill has them (skills-prw/*/); the ticket \
board's README (plugins/ticketboard/README.md, once it is there)",
        DEV_PAGES.join(", ")
    );
    let (from, upto) = (&r.from, &r.upto);
    let which = if all {
        "This is the weekly sweep: read every page below, whatever shipped. ".to_string()
    } else {
        format!(
            "What shipped since the last sweep: the releases after {from} up to {upto}, CHANGELOG.md's sections above \
\"## {from}\", git -C {repo} log --oneline {from}..origin/main and git -C {repo} diff --stat {from} \
origin/main. Read the pages below that those changes touch: a page about a part of the app that changed, or \
one a release changed. "
        )
    };
    format!(
        "Once a day the pr-watch queue \
runner sweeps the docs for words and pictures that no longer match the app, and you are that short session, \
started by the runner; nobody is watching. First git -C {repo} fetch -q origin; read everything as it is on \
origin/main (git -C {repo} show origin/main:<path>, git -C {repo} grep -n <words> origin/main -- <paths>). \
{which}The pages: {pages}. A drift is words that no longer say what the app does or shows: a button, a setting, a \
step or a name that is gone, renamed or moved; check each against the code on origin/main, never from memory. \
For each drift: {t}/{PROGRAM} run docsweep drift <page> \"<what it still says, a few words>\" \"<what is true now, a \
few words>\" <the release that changed it, vX.Y.Z>; <page> is the path of the file that holds the words, from \
the repo root. A picture that shows an old look while its page's words still match: \
{t}/{PROGRAM} run docsweep picture <page> <the picture's path from the repo root> <vX.Y.Z>; the pictures of a \
page with a drift are listed by themselves. Skip what a queued item ({t}/queue/app/*.json) already fixes. Change nothing \
yourself: never edit a file, commit, push or queue; the runner queues one item per page from what you found, \
after you end. Never end your reply while something of yours runs. End with exactly one last line: READY docs, \
or FAILED docs · <why>."
    )
}

/// Once a day (or at once with `now`): the docs sweep. True when it ran
pub fn docs_day(w: &mut dyn SweepWorld, now: bool) -> bool {
    if !now && w.swept_ago().is_some_and(|ago| ago < DAY) {
        return false;
    }
    let weekly = w.all_ago().is_none_or(|ago| ago >= WEEK);
    w.swept(weekly); // first: a session that dies is not run again for a day
    let r = w.begin();
    let all = weekly || r.from.is_empty(); // no last sweep to start from: every page
    if !all && r.from == r.upto {
        w.say(&format!("docs sweep: nothing released since {}", r.from));
        return true;
    }
    w.say(&if all { "docs sweep: the weekly read of every page".to_string() } else { format!("docs sweep: the pages the releases after {} touched", r.from) });
    let task = sweep_prompt(&w.tools(), &w.repo(), all, &r);
    let result = w.session(&task, "docsweep");
    let did = w.queue(result.starts_with("READY")); // what it found is queued, finished or not
    w.say(&format!("docs sweep: {did}"));
    true
}

/// The real world of the sweep in a tools folder
pub struct Real {
    session: Session,
}

/// The sweep's real world for the queue `q`
pub fn real(q: &Queue) -> Real {
    Real { session: Session::at(&q.tools, &q.repo, Flags::default()) }
}

impl Real {
    fn q(&self) -> &Queue {
        &self.session.ship.q
    }

    fn state(&self, name: &str) -> std::path::PathBuf {
        self.q().tools.join("state").join(name)
    }

    /// One of the record's verbs (mod.rs): what it printed
    fn record(&self, words: &[&str]) -> String {
        printed(super::run_on(self.q(), &words.iter().map(|w| w.to_string()).collect::<Vec<_>>()))
    }
}

impl SweepWorld for Real {
    fn tools(&self) -> String {
        self.q().tools.display().to_string()
    }

    fn repo(&self) -> String {
        self.q().repo.display().to_string()
    }

    fn swept_ago(&mut self) -> Option<u64> {
        age_of(&self.state(".docswept"))
    }

    fn all_ago(&mut self) -> Option<u64> {
        age_of(&self.state(".docswept-all"))
    }

    fn swept(&mut self, all: bool) {
        let _ = fs::write(self.state(".docswept"), "");
        if all {
            let _ = fs::write(self.state(".docswept-all"), "");
        }
    }

    /// What it printed was no record: every page
    fn begin(&mut self) -> Releases {
        let record: Value = serde_json::from_str(&self.record(&["begin"])).unwrap_or_default();
        let word = |key: &str| record[key].as_str().unwrap_or("").to_string();
        Releases { from: word("from"), upto: word("upto") }
    }

    fn queue(&mut self, finished: bool) -> String {
        let said = self.record(if finished { &["queue"] } else { &["queue", "--unfinished"] });
        if said.is_empty() { "docsweep queue said nothing".to_string() } else { said }
    }

    fn session(&mut self, task: &str, label: &str) -> String {
        session(&self.q().tools, &self.q().repo, task, label, Opts::default()).result
    }

    fn say(&mut self, line: &str) {
        self.session.say(line);
    }
}

/// `docsweep run [--now]`: the sweep in this process
pub fn run(q: &Queue, now: bool) {
    docs_day(&mut real(q), now);
}

/// `docsweep start`: the sweep now in its own tmux session, none while it runs. What the call prints; `say`: a queue.log line
pub fn start(tools: &Path, tmux: &dyn Tmux, say: &mut dyn FnMut(&str)) -> String {
    if tmux.has(DOCS_SWEEP) {
        return format!("{DOCS_SWEEP} is already running");
    }
    tmux.start(DOCS_SWEEP, &format!("{} docsweep run --now", run_line(tools)));
    say(&format!("watchdog: started {DOCS_SWEEP}"));
    format!("started {DOCS_SWEEP}")
}
