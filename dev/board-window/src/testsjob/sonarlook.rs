use super::item::Item;
use super::JobWorld;
use crate::cmds::sonarissues::Issue;
use crate::Error;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub keys: Vec<String>,
    pub commit: String,
    pub at: String,
}

#[derive(Default)]
pub struct Scan {
    pub skipped: Option<String>,
    pub failed: Option<String>,
    pub note: Option<String>,
}

pub trait SonarWorld: JobWorld {
    fn main_commit(&mut self) -> String;
    fn seen(&mut self) -> Result<Option<Seen>, Error>;
    fn save_seen(&mut self, seen: &Seen);
    fn scan(&mut self) -> Scan;
    fn issues(&mut self) -> Result<Vec<Issue>, Error>;
    fn maintainability(&mut self) -> Result<u64, Error>;
    fn messages(&mut self, from: &str, to: &str) -> Vec<String>;
    fn mark_false(&mut self, key: &str, why: &str) -> Result<(), Error>;
    fn sonar_line(&mut self, text: &str);
}

#[derive(Clone, Debug, PartialEq)]
pub struct FalsePositive {
    pub rule: String,
    pub file: String,
    pub line: u64,
    pub why: String,
}

impl FalsePositive {
    pub fn all(messages: &[String]) -> Vec<FalsePositive> {
        static NAMED: LazyLock<&'static Regex> = LazyLock::new(|| {
            lazy_regex::regex!(r"Sonar false positive: (\S+) (\S+):(\d+), ([^\n]+)")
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

pub struct SonarLook;

impl SonarLook {
    pub fn run(w: &mut dyn SonarWorld, tag: &str) {
        let head = w.main_commit();
        match w.seen() {
            Err(why) => {
                w.say(&format!("sonar: not looked, {why}: fix or delete the file"));
                w.sonar_line("seen file unread");
            }
            Ok(Some(seen)) if seen.commit == head => {}
            Ok(seen) => Self::look(w, tag, head, seen),
        }
    }

    fn look(w: &mut dyn SonarWorld, tag: &str, head: String, seen: Option<Seen>) {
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
                ));
                return w.sonar_line("scan failed");
            }
        };
        let at = w.now().strftime("%Y-%m-%d %H:%M").to_string();
        let Some(seen) = seen else {
            w.save_seen(&Seen {
                keys: all.iter().map(|i| i.key.clone()).collect(),
                commit: head,
                at,
            });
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
                    keys.push(i.key.clone());
                    w.say(&format!(
                        "  sonar {tag}: {}: false positive, {}",
                        i.key, fp.why
                    ));
                }
                Err(why) => w.say(&format!(
                    "  sonar {tag}: {}: not marked, {}",
                    i.key,
                    Self::first_line(&why.to_string())
                )),
            }
        }
        let fresh: Vec<&Issue> = all.iter().filter(|i| !keys.contains(&i.key)).collect();
        keys.extend(
            fresh
                .iter()
                .filter(|i| Self::skipped(&i.file))
                .map(|i| i.key.clone()),
        );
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
                keys.extend(list.iter().map(|i| i.key.clone()));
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

    pub fn lane_of(file: &str) -> &'static str {
        if file.starts_with("dev/") {
            "tools"
        } else {
            "bugs"
        }
    }

    pub fn skipped(file: &str) -> bool {
        file.starts_with("dev/specs/") || file.starts_with("dev/mockups/")
    }

    pub fn item(list: &[Issue], tag: &str, at: &str, lane: &str) -> Item {
        let title = format!(
            "SonarQube: {} new finding{} on {tag}.",
            list.len(),
            if list.len() == 1 { "" } else { "s" }
        );
        let mut files: Vec<&str> = list.iter().map(|i| i.file.as_str()).collect();
        files.sort_unstable();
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
