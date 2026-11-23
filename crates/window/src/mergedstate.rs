// What the window keeps of the Merged lists: the last `GET /api/merged` answer, the lines taken off at once and the branches
// being deleted, the presses in flight and the question over the window. × takes a line off at once and nothing changes on
// GitHub; if `prw` says no, the line comes back with its reason. Delete branch and Delete merged branches… ask first and send
// nothing before their yes. The window keeps only what is shown or pressed: `prw` words the lines and works out the plans.
use crate::merged::{MergedAnswer, MergedList, MergedPr, MergedPress, MergedRow, Sure, Which};
use crate::prw::Prw;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, TryRecvError};

type Reading = Receiver<Result<MergedAnswer, String>>;

/// A press in flight, and the lines it is about.
struct Pressing {
    press: MergedPress,
    keys: Vec<String>,
    answer: Receiver<Result<String, String>>,
}

/// A question over the window: Delete branch's (of one line) or Delete merged branches…'s (of a list), and the press its red
/// button sends.
pub struct MergedQuestion {
    pub sure: Sure,
    pub press: MergedPress,
    /// Not drawn yet: Cancel takes the focus in its first frame only, so Tab can move off it.
    pub fresh: bool,
}

/// What the Merged lists keep while the window runs. Nothing here is saved.
#[derive(Default)]
pub struct MergedState {
    pub answer: Option<MergedAnswer>,
    pub failed: Option<String>,
    pub asking: Option<MergedQuestion>,
    reading: Option<Reading>,
    /// The repo the last read was asked for.
    repo: Option<String>,
    read_once: bool,
    was_shown: bool,
    /// A read asked for while another ran: it goes out when that one is in.
    again: bool,
    /// Lines taken off at once, by key: × or Clear all pressed, `prw` has not answered or the list has not been read since.
    removed: BTreeSet<String>,
    /// Lines whose press `prw` took: they leave `removed` once a read after it is in.
    settled: BTreeSet<String>,
    /// A Delete merged branches… that `prw` took waits for the same read.
    settled_all: bool,
    /// Lines whose Delete branch runs, and lists whose Delete merged branches… runs.
    deleting: BTreeSet<String>,
    deleting_all: BTreeSet<Which>,
    /// Why `prw` did not do a press, by the line's key.
    refused: BTreeMap<String, String>,
    pressing: Vec<Pressing>,
}

impl MergedState {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || !self.pressing.is_empty()
    }

    /// Whether the line of `key` is taken off the list.
    pub fn is_removed(&self, key: &str) -> bool {
        self.removed.contains(key)
    }

    pub fn is_deleting(&self, key: &str) -> bool {
        self.deleting.contains(key)
    }

    pub fn is_deleting_all(&self, which: Which) -> bool {
        self.deleting_all.contains(&which)
    }

    /// Why `prw` said no to the last press on the line of `key`, when it did.
    pub fn refusal(&self, key: &str) -> Option<&str> {
        self.refused.get(key).map(String::as_str)
    }

    /// The lines of a list that stay on it: those not taken off.
    pub fn shown<'a>(&'a self, list: &'a MergedList) -> impl Iterator<Item = &'a MergedRow> {
        list.all().filter(|row| !self.is_removed(&row.key))
    }

    /// Reads for `repo` (None for all repos). Asked while one runs, it reads again when that one is in.
    pub fn read(&mut self, prw: &dyn Prw, repo: Option<&str>) {
        self.repo = repo.map(str::to_string);
        self.read_once = true;
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.merged(self.repo.clone()));
        }
    }

    /// Reads each time a list comes on screen, and again when another repo is picked.
    pub fn opened(&mut self, prw: &dyn Prw, shown: bool, repo: Option<&str>) {
        if shown && (!self.was_shown || !self.read_once || self.repo.as_deref() != repo) {
            self.read(prw, repo);
        }
        self.was_shown = shown;
    }

    /// ×: the line goes at once and `prw` is told. Nothing changes on GitHub.
    pub fn remove(&mut self, prw: &dyn Prw, key: &str) {
        let Some(row) = self.row(key) else { return };
        let press = MergedPress::Remove(row.pr());
        self.send(prw, press, vec![key.to_string()]);
    }

    /// Clear all: every line of the list goes at once, with one press, and no question.
    pub fn clear(&mut self, prw: &dyn Prw, which: Which) {
        let rows: Vec<MergedRow> = self.lines(which);
        if rows.is_empty() {
            return;
        }
        let keys = rows.iter().map(|row| row.key.clone()).collect();
        let press = MergedPress::Clear(rows.iter().map(MergedRow::pr).collect());
        self.send(prw, press, keys);
    }

    /// Delete branch: its question, with its commits. Nothing is sent before its yes.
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

    /// Delete merged branches…: its question, with each branch it deletes and each it keeps.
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

    /// The red button of the question: sends its press, and the question goes.
    pub fn yes(&mut self, prw: &dyn Prw) {
        let Some(asked) = self.asking.take() else {
            return;
        };
        let keys = match &asked.press {
            MergedPress::Branch(pr) => vec![Self::key_of(pr)],
            MergedPress::Branches(prs) => prs.iter().map(Self::key_of).collect(),
            MergedPress::Remove(_) | MergedPress::Clear(_) => Vec::new(),
        };
        if let MergedPress::Branches(prs) = &asked.press {
            if let Some(which) = self.which_of(prs) {
                self.deleting_all.insert(which);
            }
        }
        self.deleting.extend(keys.iter().cloned());
        self.send(prw, asked.press, keys);
    }

    /// Cancel, Escape or a click outside: the question goes and nothing is sent.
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

    /// The lines of a list that are still on it.
    fn lines(&self, which: Which) -> Vec<MergedRow> {
        self.answer
            .as_ref()
            .and_then(|answer| answer.list(which))
            .map(|list| self.shown(list).cloned().collect())
            .unwrap_or_default()
    }

    /// The list whose Delete merged branches… sends these PRs.
    fn which_of(&self, prs: &[MergedPr]) -> Option<Which> {
        let first = prs.first()?;
        let answer = self.answer.as_ref()?;
        [Which::Prs, Which::Mine].into_iter().find(|which| {
            answer
                .list(*which)
                .is_some_and(|list| list.all().any(|row| row.pr() == *first))
        })
    }

    /// Sends a press. A line taken off (× and Clear all) goes at once, with no reason kept for it.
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

    /// Takes the answers that have come: a read's lists, and the presses'. The words a press answered are given back for the
    /// status bar. A press that `prw` took reads the lists again at once, and the line it took off stays off until that read is
    /// in; one it refused puts its line back with the reason.
    pub fn poll(&mut self, prw: &dyn Prw, shown: bool, repo: Option<&str>) -> Option<String> {
        self.opened(prw, shown, repo);
        let mut said = None;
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
            let words = match result {
                Ok(words) => words,
                Err(why) => why,
            };
            if !words.is_empty() {
                said = Some(words);
            }
            self.reading = None;
            self.again = false;
            let repo = self.repo.clone();
            self.read(prw, repo.as_deref());
        }
        self.take_answer(prw);
        said
    }

    /// What a press that is over changes: its lines stop being deleted; a refusal puts them back with its reason.
    fn finished(&mut self, one: &mut Pressing, result: &Result<String, String>) {
        match result {
            // the lines stay off, and "Deleting…" stays, until the read after the press is in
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
                };
                for key in &one.keys {
                    self.removed.remove(key);
                    self.refused.insert(key.clone(), format!("{lead}: {why}"));
                }
            }
        }
    }

    /// Takes the read's answer when it has come. A failed read keeps the last lists.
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
        if self.again && self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.merged(self.repo.clone()));
        }
    }
}
