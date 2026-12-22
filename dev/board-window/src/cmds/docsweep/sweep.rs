use super::item::DEV_PAGES;
use crate::cmds::devhome::DevHome;
use crate::control::SessionHost;
use crate::program::{Program, PROGRAM};
use crate::queue::Queue;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::state::SessionState as _;
use crate::session::world::Real as SessionWorld;
use crate::session::{End, Opts};
use serde_json::Value;
use std::fs;
use std::path::Path;

pub const DOCS_SWEEP: &str = "pr-watch-docs-sweep";

#[derive(Default, Debug, PartialEq)]
pub struct Releases {
    pub from: String,
    pub upto: String,
}

pub trait SweepWorld {
    fn tools(&self) -> String;
    fn repo(&self) -> String;
    fn swept(&mut self, full: bool);
    fn begin(&mut self, full: bool) -> Option<Releases>;
    fn queue(&mut self, finished: bool) -> String;
    fn session(&mut self, task: &str, label: &str) -> String;
    fn say(&mut self, line: &str);
    fn stopped(&mut self, why: &str);
}

pub fn full_batches() -> [String; 4] {
    [
        "README.md; docs/README.md; docs/using/ (each README.md)".to_string(),
        "docs/configuration/ (each README.md)".to_string(),
        "docs/install/README.md; docs/reviews/README.md; docs/troubleshooting/README.md; \
docs/how-it-works/ (each README.md); skills-prw/*/ (step gists + \"How it works\" where present)"
            .to_string(),
        format!(
            "{}; docs/development/README.md; dev/ticketboard/ticketboard/README.md",
            DEV_PAGES.join(", ")
        ),
    ]
}

pub fn all_pages() -> String {
    full_batches().join("; ")
}

pub fn sweep_prompt(t: &str, repo: &str, all: bool, r: &Releases, pages: &str) -> String {
    let home = DevHome::of(t);
    let home = home.display();
    let (from, upto) = (&r.from, &r.upto);
    let which = if all {
        "Mode: daily full sweep batch; read every page in Scope, whatever shipped.".to_string()
    } else {
        format!(
            "Mode: release sweep ({from}..{upto}); run git -C {repo} log --oneline {from}..origin/main + \
git -C {repo} diff --stat {from} origin/main; read only Scope pages touched by those changes."
        )
    };
    format!(
        "Docs sweep session (runner-started, nobody watching). \
First: git -C {repo} fetch -q origin. Read only origin/main (git -C {repo} show origin/main:<path>, \
git -C {repo} grep -n <words> origin/main -- <paths>). \
Batch git show and git grep calls per turn (parallel calls or grouped commands, never 1 page/turn). \
{which} \
Scope: {pages}. \
Drift = words != app (button/setting/step/name gone, renamed, moved); verify vs origin/main code, never memory. \
Ignore pixel sizes, animation trivia, and internal flags omitted on purpose to keep user docs scannable. \
Record each: {t}/{PROGRAM} run docsweep drift <page> \"<old, few words>\" \"<now, few words>\" <vX.Y.Z> (<page> = repo-root path). \
Skip drifts already in {home}/queue/app/*.json. \
Read-only: never edit, commit, push, or queue (runner queues after). \
Never end while anything of yours runs. \
End with exactly one last line: READY docs, or FAILED docs · <why>."
    )
}

pub fn docs_day(w: &mut dyn SweepWorld, full: bool) -> bool {
    w.swept(full);
    let Some(r) = w.begin(full) else {
        w.say("docs sweep: not run, its record could not be started");
        return false;
    };
    let all = full || r.from.is_empty();
    if !all && r.from == r.upto {
        w.say(&format!("docs sweep: nothing released since {}", r.from));
        w.queue(true);
        return true;
    }
    w.say(&if all {
        "docs sweep: the daily read of every page".to_string()
    } else {
        format!(
            "docs sweep: the pages the releases after {} touched",
            r.from
        )
    });
    let batches: Vec<String> = if all {
        full_batches().into()
    } else {
        vec![all_pages()]
    };
    let label = if all { "docsfull" } else { "docsweep" };
    let mut ready = true;
    for pages in &batches {
        let task = sweep_prompt(&w.tools(), &w.repo(), all, &r, pages);
        let result = w.session(&task, label);
        if result == End::WAITS {
            w.stopped("no source has room");
            w.say("docs sweep: not run, no source has room");
            return false;
        }
        if !result.starts_with("READY") {
            ready = false;
        }
    }
    let did = w.queue(ready);
    w.say(&format!("docs sweep: {did}"));
    ready
}

pub struct Real {
    session: SessionWorld,
}

pub fn real(q: &Queue) -> Real {
    Real {
        session: SessionWorld::at(&q.tools, &q.branch.repo, Flags::default()),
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
            &words
                .iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>(),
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

    fn swept(&mut self, full: bool) {
        let mark = if full { ".docswept-all" } else { ".docswept" };
        let _ = fs::write(self.state(mark), "");
    }

    fn begin(&mut self, full: bool) -> Option<Releases> {
        let words: &[&str] = if full {
            &["begin", "--full"]
        } else {
            &["begin"]
        };
        let record: Value = serde_json::from_str(&self.record(words)).ok()?;
        Some(Releases {
            from: record["from"].as_str().unwrap_or("").to_string(),
            upto: record["upto"].as_str()?.to_string(),
        })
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
            Opts::default(),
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

pub fn run(q: &Queue, full: bool) {
    docs_day(&mut real(q), full);
}

pub fn start(
    tools: &Path,
    host: &dyn SessionHost,
    say: &mut dyn FnMut(&str),
    full: bool,
) -> String {
    if host.has(DOCS_SWEEP) {
        return format!("{DOCS_SWEEP} is already running");
    }
    host.start(
        DOCS_SWEEP,
        &format!(
            "{} docsweep run{}",
            Program::run_line(tools),
            if full { " --full" } else { "" }
        ),
    );
    say(&format!("watchdog: started {DOCS_SWEEP}"));
    format!("started {DOCS_SWEEP}")
}
