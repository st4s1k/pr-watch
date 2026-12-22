use super::clock::Clock;
use super::git::Git;
use super::queue::ShipQueue;
use super::release::ShipRelease;
use super::short;
use crate::loops::batch::BatchItem;
use crate::testsjob::bugs::{Failed, Found};
use crate::testsjob::item::Item;
use jiff::tz::TimeZone;
use jiff::Timestamp;

const LANE: &str = "tests";

#[derive(Clone, Debug, PartialEq)]
pub enum Suite {
    Green,
    Red {
        log: String,
        failed: Vec<String>,
        found: Found,
    },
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

    pub fn waits(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        look: bool,
    ) -> Option<String> {
        let listed = queue.freeze(LANE).unwrap_or_default();
        if listed.is_empty() {
            return None;
        }
        let Some(queued) = queue.queued_now(LANE) else {
            return Some("  release waits: the tests lane could not be read".to_string());
        };
        let mut parked = vec![];
        for id in listed.iter().filter(|id| !queued.contains(id)) {
            if let Some((title, text)) = queue.parked_text(LANE, id) {
                let name = Self::topic(clock, queue, &title, &text);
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
            Self::recheck_frozen(git, queue, release, &still)
        };
        (left > 0).then(|| {
            format!(
                "  release waits for {left} tests-lane item{} of the red suite",
                Self::plural(left)
            )
        })
    }

    fn recheck_frozen(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        still: &[String],
    ) -> usize {
        let head = git.main_head();
        let sha = short(&head);
        let mut remaining = vec![];
        for id in still {
            let cured = queue.queued_text(LANE, id).and_then(|(title, text)| {
                let tests = BatchItem::names_of(&text);
                (!tests.is_empty()
                    && !BatchItem::flaky(&text)
                    && release.test_passes(&head, &tests))
                .then_some(title)
            });
            if let Some(title) = cured {
                let why = queue.queue_done(LANE, &title, &head);
                release.say(&if why.is_empty() {
                    format!("  frozen tests-lane item passes on {sha}: done ({title})")
                } else {
                    format!(
                        "  frozen tests-lane item passes on {sha}: not marked done: {why} ({title})"
                    )
                });
            } else {
                remaining.push(id.clone());
            }
        }
        if remaining.len() < still.len() {
            queue.keep_freeze(LANE, &remaining);
        }
        remaining.len()
    }

    pub fn run(queue: &dyn ShipQueue, release: &dyn ShipRelease, head: &str) -> Outcome {
        let sha = short(head);
        let again = queue.freeze(LANE).is_some_and(|ids| !ids.is_empty());
        release.say(&format!(
            "  release suite {}on {sha}: the full suite on main's head",
            if again { "again " } else { "" }
        ));
        match release.suite(head) {
            Self::Green => {
                release.say(&format!("  suite passed on {sha}: release goes"));
                Outcome::Go
            }
            Self::Red { log, failed, found } => {
                let failed: Vec<String> = failed
                    .into_iter()
                    .filter(|line| !BatchItem::is_page_test(&Failed::of(line).test))
                    .collect();
                if failed.is_empty() {
                    release.say(&format!("  suite on {sha}: only page tests failed, which are not queued: release goes"));
                    return Outcome::Go;
                }
                let before = queue.queued_now(LANE);
                let result = queue.queue_failures(head, &log, &failed, found);
                let skipped = result.skipped.len().min(failed.len());
                if skipped == failed.len() {
                    let fixes = Failed::unique_fixes(&result.skipped);
                    queue.keep_freeze(LANE, &[]);
                    return Outcome::Wait(format!(
                        "  release waits: the suite on {sha} is red only on tests fixed after it ({}): the next suite runs on a main that has the fix",
                        fixes.join(", ")
                    ));
                }
                let mut frozen = result.ids;
                if let Some(now) = queue.queued_now(LANE) {
                    if let Some(before) = before {
                        let new: Vec<String> = now
                            .iter()
                            .filter(|id| !before.contains(id))
                            .cloned()
                            .collect();
                        queue.mark_high(LANE, &new);
                        for id in new {
                            if !frozen.contains(&id) {
                                frozen.push(id);
                            }
                        }
                    }
                    frozen.retain(|id| now.contains(id));
                }
                queue.keep_freeze(LANE, &frozen);
                let left = failed.len() - skipped;
                Outcome::Wait(format!(
                    "  release waits: the suite on {sha} is red: {left} failure{}, queued in the tests lane",
                    Self::plural(left)
                ))
            }
            Self::Yielded(why) => {
                release.say(&format!(
                    "  release suite on {sha} yielded ({why}): waiting for the Mac, then running again"
                ));
                Outcome::Yielded
            }
            Self::Stopped(why) => Outcome::Wait(format!("  release waits: the suite on {sha} did not count ({why}); the next cut runs it again")),
        }
    }

    fn topic(clock: &dyn Clock, queue: &dyn ShipQueue, title: &str, text: &str) -> String {
        let test = title.split_whitespace().next().unwrap_or(title);
        let name = Item::name_of("red", test);
        let when = Timestamp::from_second(clock.seconds())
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
            "**A test stays red after two fixes: {test}**\nState: asking, high ({test} red after two fixes). Opened: {when}.\n\nTest: `{test}`\n{}\nLogs: {logs}\n\nThe release waits for it. Unpark it once fixed, or drop it.\n",
            notes.join("\n")
        );
        queue.write_topic(&name, &body);
        name
    }

    fn notes_of(text: &str) -> impl Iterator<Item = &str> {
        text.lines()
            .filter(|l| l.starts_with("Retry alone:") || l.starts_with("Parked:"))
    }
}
