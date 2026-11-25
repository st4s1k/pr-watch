// The SonarQube look after a tests job run (the maintainer, 2026-10-24: "run sonar before every release"; picked "Scan each
// release, queue findings"): origin/main is scanned once, in the tests job's slot, after its suite. New reliability and security
// issues of a scan become one item per lane (the maintainer, 2026-10-27: "Skip specs + one item"), grouped by file;
// maintainability is only counted. The first scan only sets the baseline. A key is queued once, ever, so an issue that is closed
// and reopens is not queued again. Docker or the server down: one line, no failure. The world comes in as a `SonarWorld`; the
// real one is world.rs. Twin of runner/ts/sonar.ts, which is gone; tests/sonarlook.rs.
use super::item::Item;
use super::JobWorld;
use crate::cmds::sonarcheck::Issue;
use crate::Error;
use regex::Regex;
use std::sync::LazyLock;

/// state/sonar-seen.json: every key queued or in the baseline, the commit scanned last and when
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub keys: Vec<String>,
    pub commit: String,
    pub at: String,
}

/// How a scan ended, all none when it went well. `skipped`: Docker or the server is down; `failed`: what the scan said; `note`: a
/// stopped container was started
#[derive(Default)]
pub struct Scan {
    pub skipped: Option<String>,
    pub failed: Option<String>,
    pub note: Option<String>,
}

pub trait SonarWorld: JobWorld {
    /// origin/main now
    fn main_commit(&mut self) -> String;
    /// None: no scan yet
    fn seen(&mut self) -> Option<Seen>;
    fn save_seen(&mut self, seen: &Seen);
    /// `sonar-rescan --quiet`
    fn scan(&mut self) -> Scan;
    /// The open reliability and security issues, or why the server did not answer
    fn issues(&mut self) -> Result<Vec<Issue>, Error>;
    /// The open maintainability count
    fn maintainability(&mut self) -> Result<u64, Error>;
    /// The commit messages on main after `from` up to `to`; none when `from` is gone
    fn messages(&mut self, from: &str, to: &str) -> Vec<String>;
    /// False positive on the server, `why` as its comment, or why it was refused
    fn mark_false(&mut self, key: &str, why: &str) -> Result<(), Error>;
    /// The Tests heading's words, in tests-job.json
    fn sonar_line(&mut self, text: &str);
}

/// A false positive a build named in its commit message
#[derive(Clone, Debug, PartialEq)]
pub struct FalsePositive {
    pub rule: String,
    pub file: String,
    pub line: u64,
    pub why: String,
}

impl FalsePositive {
    /// The false positives in those commit messages: "Sonar false positive: <rule> <file>:<line>, <why>"
    pub fn all(messages: &[String]) -> Vec<FalsePositive> {
        static NAMED: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"Sonar false positive: (\S+) (\S+):(\d+), ([^\n]+)")
                .expect("a fixed pattern")
        });
        let one = |x: regex::Captures| FalsePositive {
            rule: x[1].to_string(),
            file: x[2].to_string(),
            line: x[3].parse().unwrap_or(0),
            why: x[4].trim().to_string(),
        };
        messages
            .iter()
            .flat_map(|message| NAMED.captures_iter(message).map(one))
            .collect()
    }

    /// The open issue a false positive means: the same rule, file and line; else the one issue of that rule in that file (a later
    /// item may have moved the line)
    pub fn match_of<'a>(&self, issues: &'a [Issue]) -> Option<&'a Issue> {
        let same: Vec<&Issue> = issues
            .iter()
            .filter(|i| i.rule == self.rule && i.file == self.file)
            .collect();
        same.iter()
            .find(|i| i.line == self.line)
            .or(same.first().filter(|_| same.len() == 1))
            .copied()
    }
}

/// The SonarQube look's own functions on a `SonarWorld`: one look after a run, and the item of a scan's new issues
pub struct SonarLook;

impl SonarLook {
    /// One look after a run on release `tag`. A scan that cannot run is a line, not a stop
    pub fn run(w: &mut dyn SonarWorld, tag: &str) {
        let head = w.main_commit();
        let seen = w.seen();
        if seen.as_ref().is_some_and(|seen| seen.commit == head) {
            return; // the same main: a nightly run is not scanned again
        }
        let ran = w.scan();
        if let Some(note) = &ran.note {
            w.say(note);
        }
        if let Some(why) = &ran.failed {
            w.say(&format!("sonar: failed, {}", Self::first_line(why)));
            return w.sonar_line("scan failed");
        }
        if let Some(why) = &ran.skipped {
            w.say(&format!("sonar: skipped, {why}"));
            return w.sonar_line(if why.contains("Docker") {
                "skipped, Docker down"
            } else {
                "skipped, SonarQube down"
            });
        }
        let asked = w.issues().and_then(|all| Ok((all, w.maintainability()?)));
        let (all, maintain) = match asked {
            Ok(found) => found,
            Err(why) => {
                w.say(&format!(
                    "sonar: failed, {}",
                    Self::first_line(&why.to_string())
                )); // a server that does not answer: a line, not a stop
                return w.sonar_line("scan failed");
            }
        };
        let at = w.now().strftime("%Y-%m-%d %H:%M").to_string();
        let Some(seen) = seen else {
            w.save_seen(&Seen {
                keys: all.iter().map(|i| i.key.clone()).collect(),
                commit: head,
                at,
            }); // what is open now is never queued
            w.say(&format!("sonar: baseline set, {} issues", all.len()));
            return w.sonar_line(&format!("baseline set, {maintain} maintainability"));
        };
        let mut keys = seen.keys.clone();
        for fp in FalsePositive::all(&w.messages(&seen.commit, &head)) {
            let open: Vec<Issue> = all
                .iter()
                .filter(|i| !keys.contains(&i.key))
                .cloned()
                .collect();
            let Some(i) = fp.match_of(&open) else {
                continue;
            };
            match w.mark_false(&i.key, &fp.why) {
                Ok(()) => {
                    keys.push(i.key.clone()); // marked: the queue below skips it
                    w.say(&format!(
                        "  sonar {tag}: {}: false positive, {}",
                        i.key, fp.why
                    ));
                }
                Err(why) => w.say(&format!(
                    "  sonar {tag}: {}: not marked, {}",
                    i.key,
                    Self::first_line(&why.to_string())
                )), // refused: queued below as before
            }
        }
        let fresh: Vec<&Issue> = all.iter().filter(|i| !keys.contains(&i.key)).collect();
        keys.extend(
            fresh
                .iter()
                .filter(|i| Self::skipped(&i.file))
                .map(|i| i.key.clone()),
        ); // never queued, never asked again
        let mut queued = 0;
        for lane in ["bugs", "tools"] {
            let list: Vec<Issue> = fresh
                .iter()
                .filter(|i| !Self::skipped(&i.file) && Self::lane_of(&i.file) == lane)
                .map(|i| (*i).clone())
                .collect();
            if list.is_empty() {
                continue;
            }
            let (ok, said) = w.add(&Self::item(&list, tag, &at, lane), lane);
            w.say(&format!(
                "  sonar {tag}: {lane}: {} findings: {said}",
                list.len()
            ));
            if ok {
                keys.extend(list.iter().map(|i| i.key.clone())); // a refused one is tried at the next scan
                queued += list.len();
            }
        }
        w.save_seen(&Seen {
            keys,
            commit: head,
            at,
        });
        w.sonar_line(&format!("{queued} new queued, {maintain} maintainability"));
    }

    /// The tools have their own queue: an issue in dev/ goes there, the rest to the bugs
    pub fn lane_of(file: &str) -> &'static str {
        if file.starts_with("dev/") {
            "tools"
        } else {
            "bugs"
        }
    }

    /// What the scan never queues: the accepted pages and mockups never ship (the maintainer, 2026-10-27)
    pub fn skipped(file: &str) -> bool {
        file.starts_with("dev/specs/") || file.starts_with("dev/mockups/")
    }

    /// The one item of a scan's new issues `list` in one lane, found by the scan of release `tag` at `at` ("2026-10-25 10:05"): a
    /// line per issue under its file, with its rule, line and message
    pub fn item(list: &[Issue], tag: &str, at: &str, lane: &str) -> Item {
        let title = format!(
            "SonarQube: {} new finding{} on {tag}.",
            list.len(),
            if list.len() == 1 { "" } else { "s" }
        );
        let mut files: Vec<&str> = list.iter().map(|i| i.file.as_str()).collect();
        files.sort();
        files.dedup();
        let group = |file: &&str| {
            let lines: Vec<String> = list
                .iter()
                .filter(|i| i.file == *file)
                .map(|i| {
                    format!(
                        "- {}, line {}, {}: {}",
                        i.rule,
                        i.line,
                        i.quality.to_lowercase(),
                        i.message
                    )
                })
                .collect();
            format!("\n**{file}**\n{}", lines.join("\n"))
        };
        let groups: Vec<String> = files.iter().map(group).collect();
        let text = format!(
            "**{title}** *(S · bug)* Found by SonarQube's scan of release {tag} ({at}). Fix the code so each issue is gone for the right \
             reason; never a NOSONAR or a won't-fix.\n{}\n",
            groups.join("\n")
        );
        Item {
            name: format!("{}-{lane}", Item::name_of("sonar", tag)),
            title,
            text,
        }
    }

    fn first_line(text: &str) -> &str {
        text.lines().next().unwrap_or("")
    }
}
