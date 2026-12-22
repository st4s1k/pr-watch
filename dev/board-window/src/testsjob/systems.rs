use super::actions::{ActionsJob, ActionsRun};
use super::item::Item;
use super::JobWorld;
use crate::cmds::brokentests::Broken;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::put_unique;
use crate::error::IoAt;
use crate::githubrun::first_error;
use crate::ship::short;
use crate::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub const MOST_ITEM_TESTS: usize = 10;
pub const BUGS: &str = "bugs";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
    Macos,
}

impl System {
    pub const ALL: [System; 3] = [System::Windows, System::Linux, System::Macos];

    pub fn name(self) -> &'static str {
        match self {
            System::Windows => "windows",
            System::Linux => "linux",
            System::Macos => "macos",
        }
    }

    fn runs(self, job: &ActionsJob) -> bool {
        job.name.split('-').next() == Some(self.name())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Green,
    Broken(Broken),
    Error(String),
    Silent,
}

impl Answer {
    fn of(job: &ActionsJob) -> Answer {
        let cut = match job.conclusion.as_str() {
            "success" => return Answer::Green,
            "failure" => false,
            "cancelled" | "timed_out" => true,
            _ => return Answer::Silent,
        };
        let broken = Broken::of(&job.log);
        if !broken.names().is_empty() {
            return Answer::Broken(broken);
        }
        if cut {
            return Answer::Silent;
        }
        if job.log.is_empty() {
            return Answer::Error(format!("no log for {}", job.name));
        }
        let error = first_error(&job.steps, &job.log);
        Answer::Error(if error.is_empty() {
            "no error line in its log".to_string()
        } else {
            error
        })
    }

    fn and(self, other: Answer) -> Answer {
        match (self, other) {
            (Answer::Broken(one), Answer::Broken(two)) => Answer::Broken(one.merged(two)),
            (Answer::Broken(broken), _) | (_, Answer::Broken(broken)) => Answer::Broken(broken),
            (Answer::Error(one), Answer::Error(two)) if one != two => {
                Answer::Error(format!("{one}; {two}"))
            }
            (Answer::Error(error), _) | (_, Answer::Error(error)) => Answer::Error(error),
            (Answer::Silent, _) | (_, Answer::Silent) => Answer::Silent,
            (Answer::Green, Answer::Green) => Answer::Green,
        }
    }

    fn fails(&self) -> bool {
        matches!(self, Answer::Broken(_) | Answer::Error(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemAnswer {
    pub system: System,
    pub answer: Answer,
}

impl SystemAnswer {
    pub fn all_of(jobs: &[ActionsJob]) -> Vec<SystemAnswer> {
        System::ALL
            .into_iter()
            .map(|system| SystemAnswer {
                system,
                answer: jobs
                    .iter()
                    .filter(|job| system.runs(job))
                    .map(Answer::of)
                    .reduce(Answer::and)
                    .unwrap_or(Answer::Silent),
            })
            .collect()
    }
}

pub struct OpenBug {
    pub title: String,
    pub body: String,
}

pub trait SystemsWorld: JobWorld {
    fn listed(&mut self, system: System) -> Result<Vec<String>, Error>;
    fn list(&mut self, system: System, names: &[String]);
    fn list_path(&mut self, system: System) -> String;
    fn topic_open(&mut self, topic: &str) -> bool;
    fn open_topic(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String);
    fn open_bugs(&mut self) -> Vec<OpenBug>;
}

pub struct SystemsReport<'a> {
    run: &'a ActionsRun,
}

impl SystemsReport<'_> {
    pub fn tell(w: &mut dyn SystemsWorld, run: &ActionsRun) {
        let report = SystemsReport { run };
        report.say_answers(w);
        for one in &run.systems {
            if one.system == System::Macos && !run.failed.is_empty() {
                continue;
            }
            match &one.answer {
                Answer::Green => w.list(one.system, &[]),
                Answer::Broken(broken) => report.broken(w, one.system, broken),
                Answer::Error(error) => report.error(w, one.system, error),
                Answer::Silent => {}
            }
        }
    }

    fn named(&self, keep: impl Fn(&Answer) -> bool) -> String {
        self.run
            .systems
            .iter()
            .filter(|one| keep(&one.answer))
            .map(|one| one.system.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn say_answers(&self, w: &mut dyn SystemsWorld) {
        let at = format!("systems {}:", short(&self.run.sha));
        let bad = self.named(Answer::fails);
        let silent = self.named(|answer| *answer == Answer::Silent);
        if !bad.is_empty() {
            w.say(&format!("{at} fails on {bad}"));
        }
        if !silent.is_empty() {
            w.say(&format!(
                "{at} no answer from {silent} (log {})",
                self.run.systems_log
            ));
        }
        let green = self.named(|answer| *answer == Answer::Green);
        if bad.is_empty() && silent.is_empty() && !green.is_empty() {
            w.say(&format!("{at} {green} green"));
        }
    }

    fn broken(&self, w: &mut dyn SystemsWorld, system: System, broken: &Broken) {
        let name = system.name();
        self.say_of(
            w,
            system,
            &format!("{}, log {}", broken.line(), self.run.systems_log),
        );
        let before = match w.listed(system) {
            Ok(before) => before,
            Err(why) => return w.say(&format!("  {name}: no item, its list was not read: {why}")),
        };
        let new = broken.new_since(&before);
        if new.is_empty() || self.take(w, system, broken, &new) {
            w.list(system, &broken.listed_after(&before));
        }
    }

    fn take(
        &self,
        w: &mut dyn SystemsWorld,
        system: System,
        broken: &Broken,
        new: &[String],
    ) -> bool {
        let name = system.name();
        let topic = format!("systems-{name}");
        if w.topic_open(&topic) {
            w.say(&format!(
                "  {name}: {} new, topic {topic} is open",
                new.len()
            ));
            return true;
        }
        if new.len() > MOST_ITEM_TESTS {
            return self.open_topic(w, system, &topic, broken, new.len());
        }
        let found = format!(
            "{} tests fail or hang on {name} that the check before did not list: {}. The failed job's log is {}: \
             read it for each test's message and find the cause.",
            new.len(),
            new.join("; "),
            self.log_in_item()
        );
        self.queue(w, system, new, &found)
    }

    fn error(&self, w: &mut dyn SystemsWorld, system: System, error: &str) {
        self.say_of(w, system, error);
        let found = format!(
            "cargo fmt, clippy or test fails on {}. Error: {error}. The failed job's log is {}: read it and find the cause.",
            system.name(),
            self.log_in_item()
        );
        self.queue(w, system, &[error.to_string()], &found);
    }

    fn say_of(&self, w: &mut dyn SystemsWorld, system: System, words: &str) {
        w.say(&format!(
            "systems {}: {}: {words}",
            short(&self.run.sha),
            system.name()
        ));
    }

    fn log_in_item(&self) -> String {
        let log = &self.run.systems_log;
        format!(
            "{{DEV_HOME}}/sessions/{}",
            log.rsplit('/').next().unwrap_or(log)
        )
    }

    fn queue(
        &self,
        w: &mut dyn SystemsWorld,
        system: System,
        causes: &[String],
        found: &str,
    ) -> bool {
        let name = system.name();
        if let Some(bug) = already_open(&w.open_bugs(), system, causes) {
            w.say(&format!("  {name}: skipped, already open ({})", bug.title));
            return true;
        }
        let sha7 = short(&self.run.sha);
        let title = format!("{name} fails on {sha7} ({}).", self.run.night);
        let text = format!(
            "**{title}** *(S · bug)* Found by the check of the three systems on main's head {sha7} ({}): {found} \
             Fix the code for that system, and keep what differs per system behind the core adapter (dev/specs/rust-migration.md, \
             rule 4). Add a test that fails without the fix, where this Mac can run it. The next nightly run checks {name} again.\n",
            w.now().strftime("%Y-%m-%d %H:%M")
        );
        let item = Item {
            name: format!("systems-{name}-{sha7}"),
            title,
            text,
        };
        let (taken, said) = w.add(&item, BUGS);
        w.say(&format!("  {name}: {said}"));
        taken
    }

    fn open_topic(
        &self,
        w: &mut dyn SystemsWorld,
        system: System,
        topic: &str,
        broken: &Broken,
        new: usize,
    ) -> bool {
        let (name, sha7, log) = (system.name(), short(&self.run.sha), &self.run.systems_log);
        let (list, day) = (w.list_path(system), w.now().strftime("%Y-%m-%d"));
        let text = format!(
            "# {topic}\n\n\
             State: open. Opened: {day}\n\n\
             {new} new failed or hung tests on {name} at main's head {sha7}, more than {MOST_ITEM_TESTS}: one item cannot hold them.\n\n\
             ## Facts\n\n\
             - The check of the three systems on {sha7} said for {name}: {}.\n\
             - The list of every failed and hung {name} test, one a line: {list}. The run's log: {log}.\n",
            broken.line()
        );
        let brief = format!(
            "Read the list of failed and hung {name} tests at {list} (the run's log: {log}). Group the tests by cause, app faults first, \
             and queue one item per cause; leave out tests that a queued item already names (`prw-dev run overlap`, the queue's folders)."
        );
        let (taken, said) = w.open_topic(topic, &text, &brief);
        w.say(&format!("  {name}: {said}"));
        taken
    }
}

fn already_open<'a>(open: &'a [OpenBug], system: System, causes: &[String]) -> Option<&'a OpenBug> {
    let start = format!("{} fails on ", system.name());
    open.iter().find(|bug| {
        bug.title.to_ascii_lowercase().starts_with(&start)
            && causes.iter().all(|cause| bug.body.contains(cause))
    })
}

pub struct BrokenList {
    state: PathBuf,
}

impl BrokenList {
    pub fn of(tools: &Path) -> BrokenList {
        BrokenList {
            state: DevHome::of(tools).join("state"),
        }
    }

    pub fn path(&self, system: System) -> PathBuf {
        self.state
            .join(format!("systems-{}-tests.txt", system.name()))
    }

    pub fn read(&self, system: System) -> Result<Vec<String>, Error> {
        let path = self.path(system);
        match fs::read_to_string(&path) {
            Ok(text) => Ok(text.lines().map(String::from).collect()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(vec![]),
            Err(source) => Err(source).at(path.display().to_string()),
        }
    }

    pub fn write(&self, system: System, names: &[String]) {
        let _ = fs::create_dir_all(&self.state);
        let mut text = names.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        let _ = put_unique(&self.path(system), &text);
    }
}
