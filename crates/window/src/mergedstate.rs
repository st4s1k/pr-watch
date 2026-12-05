use crate::merged::{MergedAnswer, MergedList, MergedPr, MergedPress, MergedRow, Sure, Which};
use crate::prw::Prw;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, TryRecvError};

type Reading = Receiver<Result<MergedAnswer, String>>;

struct Pressing {
    press: MergedPress,
    keys: Vec<String>,
    answer: Receiver<Result<String, String>>,
}

pub struct MergedQuestion {
    pub sure: Sure,
    pub press: MergedPress,
    pub fresh: bool,
}

#[derive(Default)]
struct ReadFlags {
    once: bool,
    was_shown: bool,
    again: bool,
}

#[derive(Default)]
pub struct MergedState {
    pub answer: Option<MergedAnswer>,
    pub failed: Option<String>,
    pub asking: Option<MergedQuestion>,
    reading: Option<Reading>,
    repo: Option<String>,
    read: ReadFlags,
    removed: BTreeSet<String>,
    settled: BTreeSet<String>,
    settled_all: bool,
    deleting: BTreeSet<String>,
    deleting_all: BTreeSet<Which>,
    refused: BTreeMap<String, String>,
    pressing: Vec<Pressing>,
}

impl MergedState {
    pub fn is_removed(&self, key: &str) -> bool {
        self.removed.contains(key)
    }

    pub fn is_deleting(&self, key: &str) -> bool {
        self.deleting.contains(key)
    }

    pub fn is_deleting_all(&self, which: Which) -> bool {
        self.deleting_all.contains(&which)
    }

    pub fn refusal(&self, key: &str) -> Option<&str> {
        self.refused.get(key).map(String::as_str)
    }

    pub fn shown<'a>(&'a self, list: &'a MergedList) -> impl Iterator<Item = &'a MergedRow> {
        list.all().filter(|row| !self.is_removed(&row.key))
    }

    pub fn read(&mut self, prw: &dyn Prw, repo: Option<&str>) {
        self.repo = repo.map(str::to_string);
        self.read.once = true;
        if self.reading.is_some() {
            self.read.again = true;
        } else {
            self.reading = Some(prw.merged(self.repo.clone()));
        }
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool, repo: Option<&str>) {
        if shown && (!self.read.was_shown || !self.read.once || self.repo.as_deref() != repo) {
            self.read(prw, repo);
        }
        self.read.was_shown = shown;
    }

    pub fn remove(&mut self, prw: &dyn Prw, key: &str) {
        let Some(row) = self.row(key) else { return };
        let press = MergedPress::Remove(row.pr());
        self.send(prw, press, vec![key.to_string()]);
    }

    pub fn clear(&mut self, prw: &dyn Prw, which: Which) {
        let rows: Vec<MergedRow> = self.lines(which);
        if rows.is_empty() {
            return;
        }
        let keys = rows.iter().map(|row| row.key.clone()).collect();
        let press = MergedPress::Clear(rows.iter().map(MergedRow::pr).collect());
        self.send(prw, press, keys);
    }

    pub fn tick(&mut self, prw: &dyn Prw, key: &str, step: String, ticked: bool) {
        let Some(row) = self.row(key) else { return };
        let press = MergedPress::Hand(row.pr(), step, ticked);
        self.send(prw, press, vec![key.to_string()]);
    }

    pub fn ask_branch(&mut self, key: &str) {
        let Some(row) = self.row(key) else { return };
        let Some(sure) = row.delete.as_ref().and_then(|delete| delete.ask.clone()) else {
            return;
        };
        self.asking = Some(MergedQuestion {
            sure,
            press: MergedPress::Branch(row.pr()),
            fresh: true,
        });
    }

    pub fn ask_branches(&mut self, which: Which) {
        let bulk = self
            .answer
            .as_ref()
            .and_then(|answer| answer.list(which))
            .and_then(|list| list.bulk.clone());
        if let Some(bulk) = bulk.filter(|_| !self.is_deleting_all(which)) {
            self.asking = Some(MergedQuestion {
                sure: bulk.sure,
                press: MergedPress::Branches(bulk.prs),
                fresh: true,
            });
        }
    }

    pub fn yes(&mut self, prw: &dyn Prw) {
        let Some(asked) = self.asking.take() else {
            return;
        };
        let keys = match &asked.press {
            MergedPress::Branch(pr) => vec![Self::key_of(pr)],
            MergedPress::Branches(prs) => prs.iter().map(Self::key_of).collect(),
            MergedPress::Remove(_) | MergedPress::Clear(_) | MergedPress::Hand(..) => Vec::new(),
        };
        if let MergedPress::Branches(prs) = &asked.press {
            if let Some(which) = self.which_of(prs) {
                self.deleting_all.insert(which);
            }
        }
        self.deleting.extend(keys.iter().cloned());
        self.send(prw, asked.press, keys);
    }

    pub fn no(&mut self) {
        self.asking = None;
    }

    fn key_of(pr: &MergedPr) -> String {
        format!("{}#{}", pr.repo, pr.pr)
    }

    fn row(&self, key: &str) -> Option<MergedRow> {
        let answer = self.answer.as_ref()?;
        [Which::Prs, Which::Mine]
            .into_iter()
            .filter_map(|which| answer.list(which))
            .flat_map(MergedList::all)
            .find(|row| row.key == key)
            .cloned()
    }

    fn lines(&self, which: Which) -> Vec<MergedRow> {
        self.answer
            .as_ref()
            .and_then(|answer| answer.list(which))
            .map(|list| self.shown(list).cloned().collect())
            .unwrap_or_default()
    }

    fn which_of(&self, prs: &[MergedPr]) -> Option<Which> {
        let first = prs.first()?;
        let answer = self.answer.as_ref()?;
        [Which::Prs, Which::Mine].into_iter().find(|which| {
            answer
                .list(*which)
                .is_some_and(|list| list.all().any(|row| row.pr() == *first))
        })
    }

    fn send(&mut self, prw: &dyn Prw, press: MergedPress, keys: Vec<String>) {
        for key in &keys {
            self.refused.remove(key);
        }
        if matches!(press, MergedPress::Remove(_) | MergedPress::Clear(_)) {
            self.removed.extend(keys.iter().cloned());
        }
        let answer = prw.merged_press(press.clone());
        self.pressing.push(Pressing {
            press,
            keys,
            answer,
        });
    }

    pub fn poll(
        &mut self,
        prw: &dyn Prw,
        shown: bool,
        repo: Option<&str>,
    ) -> Option<Result<String, String>> {
        self.opened(prw, shown, repo);
        let mut answered = None;
        for mut one in std::mem::take(&mut self.pressing) {
            let result = match one.answer.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    self.pressing.push(one);
                    continue;
                }
                Err(TryRecvError::Disconnected) => {
                    Err("The press ended without an answer".to_string())
                }
            };
            self.finished(&mut one, &result);
            answered = Some(result);
            self.reading = None;
            self.read.again = false;
            let repo = self.repo.clone();
            self.read(prw, repo.as_deref());
        }
        self.take_answer(prw);
        answered
    }

    fn finished(&mut self, one: &mut Pressing, result: &Result<String, String>) {
        match result {
            Ok(_) => {
                self.settled.extend(one.keys.iter().cloned());
                self.settled_all |= matches!(one.press, MergedPress::Branches(_));
            }
            Err(why) => {
                for key in &one.keys {
                    self.deleting.remove(key);
                }
                if matches!(one.press, MergedPress::Branches(_)) {
                    self.deleting_all.clear();
                }
                let lead = match one.press {
                    MergedPress::Remove(_) => "Not removed",
                    MergedPress::Clear(_) => "Not cleared",
                    MergedPress::Branch(_) | MergedPress::Branches(_) => "Not deleted",
                    MergedPress::Hand(..) => "Not saved",
                };
                for key in &one.keys {
                    self.removed.remove(key);
                    self.refused.insert(key.clone(), format!("{lead}: {why}"));
                }
            }
        }
    }

    fn take_answer(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(
                    "Reading the merged lists ended without an answer".into(),
                )),
            };
            if let Some(result) = result {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.failed = None;
                        self.answer = Some(answer);
                        let settled = std::mem::take(&mut self.settled);
                        self.removed.retain(|key| !settled.contains(key));
                        self.deleting.retain(|key| !settled.contains(key));
                        if std::mem::take(&mut self.settled_all) {
                            self.deleting_all.clear();
                        }
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.read.again && self.reading.is_none() {
            self.read.again = false;
            self.reading = Some(prw.merged(self.repo.clone()));
        }
    }
}
