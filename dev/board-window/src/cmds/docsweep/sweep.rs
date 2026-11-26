use super::item::DEV_PAGES;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::age_of;
use crate::control::Tmux;
use crate::program::{Program, PROGRAM};
use crate::queue::Queue;
use crate::reader::jobclock;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::world::Real as SessionWorld;
use crate::session::{End, Opts, World as _};
use serde_json::Value;
use std::fs;
use std::path::Path;

const WEEK: u64 = jobclock::WEEK as u64;
pub const DOCS_SWEEP: &str = "pr-watch-docs-sweep";

#[derive(Default, Debug, PartialEq)]
pub struct Releases {
    pub from: String,
    pub upto: String,
}

pub trait SweepWorld {
    fn tools(&self) -> String;
    fn repo(&self) -> String;
    fn all_ago(&mut self) -> Option<u64>;
    fn swept(&mut self, all: bool);
    fn begin(&mut self, upto: &str) -> Releases;
    fn queue(&mut self, finished: bool) -> String;
    fn session(&mut self, task: &str, label: &str) -> String;
    fn say(&mut self, line: &str);
    fn stopped(&mut self, why: &str);
}

pub fn sweep_prompt(t: &str, repo: &str, all: bool, r: &Releases) -> String {
    let home = DevHome::of(t);
    let home = home.display();
    let pages = format!(
        "README.md; docs/ (each README.md); {}; the tour's stops (dashboard/ui/tourchapters/tourchapters.js, its \
TOUR); each skill's step gists and its \"How it works\" text, where a skill has them (skills-prw/*/); the ticket \
board's README (dev/ticketboard/ticketboard/README.md)",
        DEV_PAGES.join(", ")
    );
    let (from, upto) = (&r.from, &r.upto);
    let which = if all {
        "This is the weekly sweep: read every page below, whatever shipped. ".to_string()
    } else {
        format!(
            "What shipped since the last sweep: the changes after {from} up to {upto}, \
git -C {repo} log --oneline {from}..origin/main and git -C {repo} diff --stat {from} \
origin/main. Read the pages below that those changes touch: a page about a part of the app that changed, or \
one a release changed. "
        )
    };
    format!(
        "The pr-watch queue \
runner sweeps the docs for words and pictures that no longer match the app, and you are that short session, \
started by the runner; nobody is watching. First git -C {repo} fetch -q origin; read everything as it is on \
origin/main (git -C {repo} show origin/main:<path>, git -C {repo} grep -n <words> origin/main -- <paths>). \
{which}The pages: {pages}. A drift is words that no longer say what the app does or shows: a button, a setting, a \
step or a name that is gone, renamed or moved; check each against the code on origin/main, never from memory. \
For each drift: {t}/{PROGRAM} run docsweep drift <page> \"<what it still says, a few words>\" \"<what is true now, a \
few words>\" <the release that changed it, vX.Y.Z>; <page> is the path of the file that holds the words, from \
the repo root. A picture that shows an old look while its page's words still match: \
{t}/{PROGRAM} run docsweep picture <page> <the picture's path from the repo root> <vX.Y.Z>; the pictures of a \
page with a drift are listed by themselves. Skip what a queued item ({home}/queue/app/*.json) already fixes. Change nothing \
yourself: never edit a file, commit, push or queue; the runner queues one item per page from what you found, \
after you end. Never end your reply while something of yours runs. End with exactly one last line: READY docs, \
or FAILED docs · <why>."
    )
}

pub fn docs_day(w: &mut dyn SweepWorld, upto: &str) -> bool {
    let weekly = w.all_ago().is_none_or(|ago| ago >= WEEK);
    w.swept(weekly);
    let r = w.begin(upto);
    let all = weekly || r.from.is_empty();
    if !all && r.from == r.upto {
        w.say(&format!("docs sweep: nothing released since {}", r.from));
        w.queue(true);
        return true;
    }
    w.say(&if all {
        "docs sweep: the weekly read of every page".to_string()
    } else {
        format!(
            "docs sweep: the pages the releases after {} touched",
            r.from
        )
    });
    let task = sweep_prompt(&w.tools(), &w.repo(), all, &r);
    let result = w.session(&task, "docsweep");
    if result == End::WAITS {
        w.stopped("no source has room");
        w.say("docs sweep: not run, no source has room");
        return false;
    }
    let ready = result.starts_with("READY");
    let did = w.queue(ready);
    w.say(&format!("docs sweep: {did}"));
    ready
}

pub struct Real {
    session: SessionWorld,
    no_source_wait: bool,
}

pub fn real(q: &Queue) -> Real {
    Real {
        session: SessionWorld::at(&q.tools, &q.branch.repo, Flags::default()),
        no_source_wait: false,
    }
}

impl Real {
    fn q(&self) -> &Queue {
        &self.session.ship.q
    }

    fn state(&self, name: &str) -> std::path::PathBuf {
        DevHome::of(&self.q().tools).join("state").join(name)
    }

    fn record(&self, words: &[&str]) -> String {
        super::run_on(
            self.q(),
            &words.iter().map(|w| w.to_string()).collect::<Vec<_>>(),
        )
        .printed()
    }
}

impl SweepWorld for Real {
    fn tools(&self) -> String {
        self.q().tools.display().to_string()
    }

    fn repo(&self) -> String {
        self.q().branch.repo.display().to_string()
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

    fn begin(&mut self, upto: &str) -> Releases {
        let record: Value =
            serde_json::from_str(&self.record(&["begin", upto])).unwrap_or_default();
        let word = |key: &str| record[key].as_str().unwrap_or("").to_string();
        Releases {
            from: word("from"),
            upto: word("upto"),
        }
    }

    fn queue(&mut self, finished: bool) -> String {
        let said = self.record(if finished {
            &["queue"]
        } else {
            &["queue", "--unfinished"]
        });
        if said.is_empty() {
            "docsweep queue said nothing".to_string()
        } else {
            said
        }
    }

    fn session(&mut self, task: &str, label: &str) -> String {
        SessionCmd::start(
            &self.q().tools,
            &self.q().branch.repo,
            task,
            label,
            Opts {
                no_source_wait: self.no_source_wait,
                ..Opts::default()
            },
        )
        .result
    }

    fn say(&mut self, line: &str) {
        self.session.say(line);
    }

    fn stopped(&mut self, why: &str) {
        super::stopped(self.q(), why);
    }
}

pub fn run(q: &Queue, upto: &str) {
    let mut r = real(q);
    r.no_source_wait = !upto.is_empty();
    docs_day(&mut r, upto);
}

pub fn start(tools: &Path, tmux: &dyn Tmux, say: &mut dyn FnMut(&str)) -> String {
    if tmux.has(DOCS_SWEEP) {
        return format!("{DOCS_SWEEP} is already running");
    }
    tmux.start(
        DOCS_SWEEP,
        &format!("{} docsweep run", Program::run_line(tools)),
    );
    say(&format!("watchdog: started {DOCS_SWEEP}"));
    format!("started {DOCS_SWEEP}")
}
