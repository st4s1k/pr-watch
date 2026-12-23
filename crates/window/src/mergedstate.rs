use crate::merged::{
    MergedAnswer, MergedBranch, MergedList, MergedPr, MergedPress, MergedPressed, MergedRow, Sure,
    Which,
};
use crate::mergedview::MergedGo;
use crate::prw::Prw;
use crate::reading::Reading;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Receiver;

struct Pressing {
    press: MergedPress,
    keys: Vec<String>,
    answer: Receiver<Result<MergedPressed, String>>,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergedSpot {
    Today,
    Older,
}

#[derive(Default)]
pub struct MergedState {
    pub asking: Option<MergedQuestion>,
    reading: Reading<MergedAnswer>,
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
    pub fn answer(&self) -> Option<&MergedAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<MergedAnswer>) {
        self.reading.set_answer(answer);
    }

    pub fn is_removed(&self, key: &str) -> bool {
        self.removed.contains(key)
    }

    pub fn mine_spot(&self, key: &str) -> Option<MergedSpot> {
        if self.is_removed(key) {
            return None;
        }
        let list = self.answer()?.list(Which::Mine)?;
        if list.rows.iter().any(|row| row.key == key) {
            Some(MergedSpot::Today)
        } else if list.older.iter().any(|row| row.key == key) {
            Some(MergedSpot::Older)
        } else {
            None
        }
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
        let repo = self.repo.clone();
        self.reading
            .ask_as("Reading the merged lists", || prw.merged(repo));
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
            press: MergedPress::Branch(row.merged_branch()),
            fresh: true,
        });
    }

    pub fn ask_branches(&mut self, which: Which) {
        let bulk = self
            .answer()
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
            MergedPress::Branch(branch) => vec![Self::key_of(&branch.pr)],
            MergedPress::Branches(branches) => branches
                .iter()
                .map(|branch| Self::key_of(&branch.pr))
                .collect(),
            MergedPress::Remove(_) | MergedPress::Clear(_) | MergedPress::Hand(..) => Vec::new(),
        };
        if let MergedPress::Branches(branches) = &asked.press {
            if let Some(which) = self.which_of(branches) {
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
        let answer = self.answer()?;
        [Which::Prs, Which::Mine]
            .into_iter()
            .filter_map(|which| answer.list(which))
            .flat_map(MergedList::all)
            .find(|row| row.key == key)
            .cloned()
    }

    fn lines(&self, which: Which) -> Vec<MergedRow> {
        self.answer()
            .and_then(|answer| answer.list(which))
            .map(|list| self.shown(list).cloned().collect())
            .unwrap_or_default()
    }

    fn which_of(&self, branches: &[MergedBranch]) -> Option<Which> {
        let first = &branches.first()?.pr;
        let answer = self.answer()?;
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

    pub fn go(&mut self, go: MergedGo, prw: &dyn Prw) {
        match go {
            MergedGo::Remove(key) => self.remove(prw, &key),
            MergedGo::Clear(which) => self.clear(prw, which),
            MergedGo::Branch(key) => self.ask_branch(&key),
            MergedGo::Branches(which) => self.ask_branches(which),
            MergedGo::Hand(key, step, ticked) => self.tick(prw, &key, step, ticked),
        }
    }

    pub fn poll(
        &mut self,
        prw: &dyn Prw,
        shown: bool,
        repo: Option<&str>,
    ) -> Option<Result<String, String>> {
        self.opened(prw, shown, repo);
        let mut answered = None;
        for one in std::mem::take(&mut self.pressing) {
            let Some(result) = Reading::recv(&one.answer, "The press") else {
                self.pressing.push(one);
                continue;
            };
            self.finished(&one, &result);
            answered = Some(result.and_then(|done| {
                if done.refused.is_empty() {
                    Ok(done.message)
                } else {
                    Err(done.message)
                }
            }));
            self.reading.cancel();
            let repo = self.repo.clone();
            self.read(prw, repo.as_deref());
        }
        self.take_answer(prw);
        answered
    }

    fn finished(&mut self, one: &Pressing, result: &Result<MergedPressed, String>) {
        let branches = matches!(one.press, MergedPress::Branches(_));
        match result {
            Ok(done) => {
                self.settled.extend(one.keys.iter().cloned());
                self.settled_all |= branches;
                for kept in &done.refused {
                    let key = Self::key_of(&kept.pr);
                    self.settled.remove(&key);
                    self.refuse(&one.press, key, &kept.message);
                }
            }
            Err(why) => {
                if branches {
                    self.deleting_all.clear();
                }
                for key in &one.keys {
                    self.refuse(&one.press, key.clone(), why);
                }
            }
        }
    }

    fn refuse(&mut self, press: &MergedPress, key: String, why: &str) {
        self.deleting.remove(&key);
        self.removed.remove(&key);
        let words = match press {
            MergedPress::Remove(_) => format!("Not removed: {why}"),
            MergedPress::Clear(_) => format!("Not cleared: {why}"),
            MergedPress::Branch(_) | MergedPress::Branches(_) => why.to_string(),
            MergedPress::Hand(..) => format!("Not saved: {why}"),
        };
        self.refused.insert(key, words);
    }

    fn take_answer(&mut self, prw: &dyn Prw) {
        let repo = self.repo.clone();
        if self.reading.poll(|| prw.merged(repo)).is_none() {
            return;
        }
        let refused = std::mem::take(&mut self.refused);
        self.refused = refused
            .into_iter()
            .filter(|(key, _)| !self.row(key).is_some_and(|row| row.gone))
            .collect();
        let settled = std::mem::take(&mut self.settled);
        let listed: BTreeSet<String> = settled
            .iter()
            .filter(|key| self.row(key).is_some())
            .cloned()
            .collect();
        let branch_there: BTreeSet<String> = settled
            .iter()
            .filter(|key| self.row(key).is_some_and(|row| !row.gone))
            .cloned()
            .collect();
        self.removed
            .retain(|key| !settled.contains(key) || listed.contains(key));
        self.deleting
            .retain(|key| !settled.contains(key) || branch_there.contains(key));
        self.settled = settled
            .into_iter()
            .filter(|key| self.removed.contains(key) || self.deleting.contains(key))
            .collect();
        if self.settled_all && self.settled.is_disjoint(&self.deleting) {
            self.settled_all = false;
            self.deleting_all.clear();
        }
    }
}
