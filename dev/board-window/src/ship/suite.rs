// The release's suite and the wait on its red tests. A release runs the full suite on main's head. A red suite queues its failing
// tests in the tests lane and releases nothing; the next cut waits for those items, then runs the suite again. A test that stays
// red after two fixes is parked: the maintainer decides, in a topic file the release names. The maintainer, 2026-11-13 03:18:
// "existing bugs finish, tests run, failed tests are fixed, tests green, release is a go".
use super::{short, World};
use crate::loops::batch::BatchItem;
use crate::testsjob::bugs::Failed;
use crate::testsjob::item::Item;
use jiff::tz::TimeZone;
use jiff::Timestamp;

const LANE: &str = "tests"; // the queue folder the red suite's items go in

/// How one suite run on a release ended: green, red with its log and the failing lines, or no result
#[derive(Clone, Debug, PartialEq)]
pub enum Suite {
    Green,
    Red { log: String, failed: Vec<String> },
    Stopped(String),
}

impl Suite {
    fn plural(n: usize) -> &'static str {
        if n == 1 {
            ""
        } else {
            "s"
        }
    }

    /// Why a cut waits on the last red suite's items (none when it does not): one of them is parked (its topic is written once,
    /// and the maintainer decides), or some are still queued
    pub fn waits(w: &mut dyn World) -> Option<String> {
        let listed = w.freeze(LANE).unwrap_or_default();
        if listed.is_empty() {
            return None;
        }
        let Some(queued) = w.queued_now(LANE) else {
            return Some("  release waits: the tests lane could not be read".to_string());
        };
        let mut parked = vec![]; // each parked item gets its topic, not only the first
        for id in listed.iter().filter(|id| !queued.contains(id)) {
            if let Some((title, text)) = w.parked_text(LANE, id) {
                let name = Self::topic(w, &title, &text);
                parked.push(format!("  release waits on \"{title}\", parked: the maintainer decides (dev/topics/{name}.md)"));
            }
        }
        if let Some(line) = parked.into_iter().next() {
            return Some(line);
        }
        let left = listed.iter().filter(|id| queued.contains(*id)).count();
        (left > 0).then(|| {
            format!(
                "  release waits for {left} tests-lane item{} of the red suite",
                Self::plural(left)
            )
        })
    }

    /// The suite on `head`; none when green (the release goes), else the line that says why it waits
    pub fn run(w: &mut dyn World, head: &str) -> Option<String> {
        let sha = short(head);
        let again = w.freeze(LANE).is_some_and(|ids| !ids.is_empty());
        w.say(&format!(
            "  release suite {}on {sha}: the full suite on main's head",
            if again { "again " } else { "" }
        ));
        match w.suite(head) {
            Self::Green => {
                w.say(&format!("  suite passed on {sha}: release goes"));
                None
            }
            Self::Red { log, failed } => {
                let failed: Vec<String> = failed.into_iter().filter(|line| !BatchItem::is_page_test(&Failed::of(line).test)).collect(); // a page test is no bug
                if failed.is_empty() {
                    w.say(&format!("  suite on {sha}: only page tests failed, which are not queued: release goes"));
                    return None;
                }
                let before = w.queued_now(LANE); // none: the look failed, so no fix can be told new
                w.queue_failures(head, &log, &failed);
                let now = w.queued_now(LANE).unwrap_or_default();
                if let Some(before) = before {
                    let new: Vec<String> = now.iter().filter(|id| !before.contains(id)).cloned().collect();
                    w.mark_vip(LANE, &new, "the release"); // a red main holds the release: its fixes build first
                }
                w.keep_freeze(LANE, &now);
                Some(format!("  release waits: the suite on {sha} is red: {} failure{}, queued in the tests lane", failed.len(), Self::plural(failed.len())))
            }
            Self::Stopped(why) => Some(format!("  release waits: the suite on {sha} did not count ({why}); the next cut runs it again")),
        }
    }

    /// The topic of a test that stays red: written once, its name returned (a file there is the maintainer's: never overwritten)
    fn topic(w: &mut dyn World, title: &str, text: &str) -> String {
        let test = title.split_whitespace().next().unwrap_or(title);
        let name = Item::name_of("red", test);
        let when = Timestamp::from_second(w.seconds())
            .unwrap_or_default()
            .to_zoned(TimeZone::system())
            .strftime("%Y-%m-%d %H:%M")
            .to_string();
        let notes: Vec<String> = Self::notes_of(text).map(|l| format!("- {l}")).collect();
        let logs: Vec<&str> = Self::notes_of(text)
            .flat_map(str::split_whitespace)
            .map(|word| word.trim_end_matches([',', ';', ')', '.']))
            .filter(|word| word.ends_with(".log") || word.ends_with(".txt"))
            .collect();
        let logs = if logs.is_empty() {
            "unknown".to_string()
        } else {
            logs.join(", ")
        };
        let body = format!(
            "**A test stays red after two fixes: {test}**\nState: waiting, VIP ({test} red after two fixes). Opened: {when}.\n\nTest: `{test}`\n{}\nLogs: {logs}\n\nThe release waits for it. Unpark it once fixed, or drop it.\n",
            notes.join("\n")
        );
        w.write_topic(&name, &body);
        name
    }

    /// The lines of a parked item that say why it parked: each "Retry alone:" and "Parked:" line
    fn notes_of(text: &str) -> impl Iterator<Item = &str> {
        text.lines()
            .filter(|l| l.starts_with("Retry alone:") || l.starts_with("Parked:"))
    }
}
