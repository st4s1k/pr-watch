use crate::ship::cargo::Cargo;
use crate::testsjob::actions::strip_timestamps;
use lazy_regex::regex;
use std::collections::BTreeSet;
use std::fmt::Write as _;

pub const CUT_MINUTES: u64 = 45;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bad {
    pub name: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Broken {
    pub fails: Vec<Bad>,
    pub hangs: Vec<Bad>,
    pub passed: BTreeSet<String>,
    pub total: u64,
    pub ended: u64,
    pub cut: bool,
}

struct Pass {
    total: u64,
    ended: u64,
    summed: bool,
}

impl Broken {
    pub fn of(log: &str) -> Broken {
        let text = strip_timestamps(log);
        let mut passes: Vec<Pass> = vec![];
        let mut hung: BTreeSet<String> = BTreeSet::new();
        let mut passed: BTreeSet<String> = BTreeSet::new();
        for line in text.lines() {
            if let Some(found) = regex!(r"^\s*Starting (\d+) tests?").captures(line) {
                passes.push(Pass {
                    total: found[1].parse().unwrap_or(0),
                    ended: 0,
                    summed: false,
                });
            } else if regex!(r"^\s*Summary \[").is_match(line) {
                if let Some(last) = passes.last_mut() {
                    last.summed = true;
                }
            } else if let Some(found) =
                regex!(r"^ *[A-Z-]+ +\[[^\]]*\] +\( *(\d+)/\d+\)").captures(line)
            {
                if let Some(last) = passes.last_mut() {
                    last.ended = last.ended.max(found[1].parse().unwrap_or(0));
                }
            }
            if let Some(found) =
                regex!(r"^ *(TIMEOUT|PASS) +\[[^\]]*\] +(?:\( *\d+/\d+\) +)?(\S+) (\S+)")
                    .captures(line)
            {
                let name = format!("{}::{}", &found[2], &found[3]);
                if &found[1] == "PASS" {
                    passed.insert(name);
                } else {
                    hung.insert(name);
                }
            }
        }
        let mut broken = Broken {
            passed,
            total: passes.iter().map(|p| p.total).sum(),
            ended: passes.iter().map(|p| p.ended).sum(),
            cut: passes.iter().any(|p| !p.summed),
            ..Broken::default()
        };
        for line in Cargo::nextest_failures(&text) {
            let rest = line.strip_prefix("FAIL ").unwrap_or(&line);
            let (name, error) = rest.split_once(": ").unwrap_or((rest, ""));
            let bad = Bad {
                name: name.to_string(),
                error: error.to_string(),
            };
            if hung.contains(name) {
                broken.hangs.push(bad);
            } else {
                broken.fails.push(bad);
            }
        }
        broken
    }

    #[must_use]
    pub fn merged(mut self, other: Broken) -> Broken {
        for bad in other.fails {
            if !self.fails.iter().any(|b| b.name == bad.name) {
                self.fails.push(bad);
            }
        }
        for bad in other.hangs {
            if !self.hangs.iter().any(|b| b.name == bad.name) {
                self.hangs.push(bad);
            }
        }
        self.passed.extend(other.passed);
        self.total = self.total.saturating_add(other.total);
        self.ended = self.ended.saturating_add(other.ended);
        self.cut |= other.cut;
        self
    }

    pub fn names(&self) -> Vec<String> {
        self.fails
            .iter()
            .chain(&self.hangs)
            .map(|bad| bad.name.clone())
            .collect()
    }

    pub fn never_ran(&self) -> u64 {
        self.total.saturating_sub(self.ended)
    }

    pub fn line(&self) -> String {
        let mut said = format!("{} fail, {} hang", self.fails.len(), self.hangs.len());
        if self.never_ran() > 0 {
            let _ = write!(said, ", {} never ran", self.never_ran());
        }
        if self.cut {
            let _ = write!(said, " (cut at {CUT_MINUTES} min)");
        }
        said
    }

    pub fn new_since(&self, before: &[String]) -> Vec<String> {
        let mut new: Vec<String> = self
            .names()
            .into_iter()
            .filter(|name| !before.contains(name))
            .collect();
        new.sort();
        new
    }

    pub fn listed_after(&self, before: &[String]) -> Vec<String> {
        let kept = before
            .iter()
            .filter(|name| self.cut && !self.passed.contains(*name))
            .cloned();
        kept.chain(self.names())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect()
    }
}
