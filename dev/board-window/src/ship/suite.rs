use super::{short, World};
use crate::loops::batch::BatchItem;
use crate::testsjob::bugs::Failed;
use crate::testsjob::item::Item;
use jiff::tz::TimeZone;
use jiff::Timestamp;

const LANE: &str = "tests";

#[derive(Clone, Debug, PartialEq)]
pub enum Suite {
    Green,
    Red { log: String, failed: Vec<String> },
    Yielded(String),
    Stopped(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Go,
    Yielded,
    Wait(String),
}

impl Suite {
    fn plural(n: usize) -> &'static str {
        if n == 1 {
            ""
        } else {
            "s"
        }
    }

    pub fn waits(w: &mut dyn World, look: bool) -> Option<String> {
        let listed = w.freeze(LANE).unwrap_or_default();
        if listed.is_empty() {
            return None;
        }
        let Some(queued) = w.queued_now(LANE) else {
            return Some("  release waits: the tests lane could not be read".to_string());
        };
        let mut parked = vec![];
        for id in listed.iter().filter(|id| !queued.contains(id)) {
            if let Some((title, text)) = w.parked_text(LANE, id) {
                let name = Self::topic(w, &title, &text);
                parked.push(format!("  release waits on \"{title}\", parked: the maintainer decides (dev/topics/{name}.md)"));
            }
        }
        if let Some(line) = parked.into_iter().next() {
            return Some(line);
        }
        let still: Vec<String> = listed
            .iter()
            .filter(|id| queued.contains(*id))
            .cloned()
            .collect();
        let left = if look || still.is_empty() {
            still.len()
        } else {
            Self::recheck_frozen(w, &still)
        };
        (left > 0).then(|| {
            format!(
                "  release waits for {left} tests-lane item{} of the red suite",
                Self::plural(left)
            )
        })
    }

    fn recheck_frozen(w: &mut dyn World, still: &[String]) -> usize {
        let head = w.main_head();
        let sha = short(&head);
        let mut remaining = vec![];
        for id in still {
            let cured = w.queued_text(LANE, id).and_then(|(title, text)| {
                let tests = BatchItem::names_of(&text);
                (!tests.is_empty() && !BatchItem::flaky(&text) && w.test_passes(&head, &tests))
                    .then_some(title)
            });
            if let Some(title) = cured {
                w.queue_done(LANE, &title, &head);
                w.say(&format!(
                    "  frozen tests-lane item passes on {sha}: done ({title})"
                ));
            } else {
                remaining.push(id.clone());
            }
        }
        if remaining.len() < still.len() {
            w.keep_freeze(LANE, &remaining);
        }
        remaining.len()
    }

    pub fn run(w: &mut dyn World, head: &str) -> Outcome {
        let sha = short(head);
        let again = w.freeze(LANE).is_some_and(|ids| !ids.is_empty());
        w.say(&format!(
            "  release suite {}on {sha}: the full suite on main's head",
            if again { "again " } else { "" }
        ));
        match w.suite(head) {
            Self::Green => {
                w.say(&format!("  suite passed on {sha}: release goes"));
                Outcome::Go
            }
            Self::Red { log, failed } => {
                let failed: Vec<String> = failed.into_iter().filter(|line| !BatchItem::is_page_test(&Failed::of(line).test)).collect();
                if failed.is_empty() {
                    w.say(&format!("  suite on {sha}: only page tests failed, which are not queued: release goes"));
                    return Outcome::Go;
                }
                let before = w.queued_now(LANE);
                let mut frozen = w.queue_failures(head, &log, &failed);
                let now = w.queued_now(LANE).unwrap_or_default();
                if let Some(before) = before {
                    let new: Vec<String> = now.iter().filter(|id| !before.contains(id)).cloned().collect();
                    w.mark_high(LANE, &new);
                    for id in new {
                        if !frozen.contains(&id) {
                            frozen.push(id);
                        }
                    }
                }
                frozen.retain(|id| now.contains(id));
                w.keep_freeze(LANE, &frozen);
                Outcome::Wait(format!("  release waits: the suite on {sha} is red: {} failure{}, queued in the tests lane", failed.len(), Self::plural(failed.len())))
            }
            Self::Yielded(why) => {
                w.say(&format!(
                    "  release suite on {sha} yielded ({why}): waiting for the Mac, then running again"
                ));
                Outcome::Yielded
            }
            Self::Stopped(why) => Outcome::Wait(format!("  release waits: the suite on {sha} did not count ({why}); the next cut runs it again")),
        }
    }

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
            .filter(|word| {
                std::path::Path::new(word)
                    .extension()
                    .is_some_and(|e| e == "log" || e == "txt")
            })
            .collect();
        let logs = if logs.is_empty() {
            "unknown".to_string()
        } else {
            logs.join(", ")
        };
        let body = format!(
            "**A test stays red after two fixes: {test}**\nState: waiting, high ({test} red after two fixes). Opened: {when}.\n\nTest: `{test}`\n{}\nLogs: {logs}\n\nThe release waits for it. Unpark it once fixed, or drop it.\n",
            notes.join("\n")
        );
        w.write_topic(&name, &body);
        name
    }

    fn notes_of(text: &str) -> impl Iterator<Item = &str> {
        text.lines()
            .filter(|l| l.starts_with("Retry alone:") || l.starts_with("Parked:"))
    }
}
