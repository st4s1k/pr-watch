// The bug items' world, read and written for real: the queue's text (the inboxes' items, and the queued items of app, bugs and
// tests), queue-add in this process, queue.log, flaky.log with its kept days, and tests-job.json. The tests job's world is made
// of it (world.rs), and a ship queues its flaky tests through it (ship/shipworld.rs). Twin of `bugWorld` in runner/ts/world.mjs.
use super::bugs::BugWorld;
use super::state::{self, Step};
use super::{Item, JobWorld};
use crate::cmds::queueadd;
use crate::queue::pair::{md_of, pairs_in};
use crate::queue::text::text_of;
use crate::reader::log::past_lines;
use crate::reader::Kept;
use crate::ship::world::{line_out, Real as Ship};
use jiff::Zoned;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const INBOXES: [&str; 3] = ["inbox", "inbox/bugs", "inbox/tests"];
const QUEUES: [&str; 3] = ["app", "bugs", "tests"]; // the lanes a failing test's item may sit in

/// The bug items' world of that runner or job
pub struct Bugs<'a>(pub &'a Ship);

/// The inbox folder's item files, in name order
fn items_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|end| end == "item")).collect();
    names.sort();
    names.iter().map(|path| fs::read_to_string(path).unwrap_or_default()).collect()
}

impl JobWorld for Bugs<'_> {
    fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    fn say(&mut self, line: &str) {
        line_out(&self.0.q.tools, &self.0.lane.tag, line, self.0.loud);
    }

    /// In this process, with no fold question: the item's file in sessions/, then the add on it
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String) {
        queueadd::add_job(&self.0.q, &item.name, &item.text, lane, false)
    }
}

impl BugWorld for Bugs<'_> {
    fn queue(&mut self) -> String {
        let q = &self.0.q;
        let inbox = INBOXES.iter().flat_map(|folder| items_in(&q.tools.join(folder)));
        let queued = QUEUES.iter().flat_map(|lane| pairs_in(&q.root, lane)).map(|item| text_of(&item, &md_of(&q.root, &item)));
        inbox.chain(queued).collect::<Vec<_>>().join("\n")
    }

    fn tests_job(&mut self, step: Step, tag: &str, test: &str) {
        state::write_step(&self.0.state("tests-job.json"), step, tag, test, &Zoned::now());
    }

    /// The kept days too: a test's flaky days are counted across them
    fn flaky_log(&mut self) -> String {
        past_lines(&mut Kept::default(), &self.0.state("flaky.log"), &Zoned::now().date().to_string()).join("\n")
    }

    fn flaky(&mut self, line: &str) {
        let log = fs::OpenOptions::new().create(true).append(true).open(self.0.state("flaky.log"));
        let _ = log.and_then(|mut log| log.write_all(line.as_bytes()));
    }
}
