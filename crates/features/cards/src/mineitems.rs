use crate::cardthread::ThreadOwner;
use prw_answers::myprs::RowMark;

use crate::items::{HandedChange, ListedFinding, SettleKind};
use crate::mineentry::{already_there, comment_settled, unmarked, Entry};
use crate::owncard::OwnCard;
use crate::team::ReviewerThread;
use crate::teammate::FailingCheck;

#[derive(Clone)]
pub(crate) struct Item {
    pub kind: String,
    pub id: String,
    pub mark: RowMark,
    pub severity: String,
    pub title: String,
    pub existing: bool,
    pub place: String,
    pub call: bool,
    pub soft: bool,
    pub who: String,
    pub words: String,
    pub criterion: Option<String>,
    pub described: Option<String>,
    pub owner: Option<ThreadOwner>,
    pub clock: String,
}

impl Item {
    pub(crate) fn new(kind: &str, id: String, mark: RowMark, title: String) -> Item {
        Item {
            kind: kind.to_string(),
            id,
            mark,
            severity: String::new(),
            title,
            existing: false,
            place: String::new(),
            call: false,
            soft: false,
            who: String::new(),
            words: String::new(),
            criterion: None,
            described: None,
            owner: None,
            clock: String::new(),
        }
    }
}

pub(crate) struct MineItems<'a> {
    pr: Entry<'a>,
}

impl<'a> MineItems<'a> {
    pub(crate) fn of(pr: &'a OwnCard) -> MineItems<'a> {
        MineItems { pr: Entry(pr) }
    }

    fn listed(&self) -> bool {
        self.pr.review.is_some() && !self.pr.reviewing()
    }

    pub(crate) fn open(&self) -> Vec<Item> {
        let mut items = self.findings(unmarked);
        items.extend(self.comments());
        items.extend(self.changes());
        items.extend(self.checks());
        items.extend(self.conflict());
        items
    }

    pub(crate) fn settled(&self) -> Vec<Item> {
        let mut items = self.findings(|finding| !unmarked(finding));
        items.extend(
            self.pr
                .from_reviewers
                .threads
                .iter()
                .filter(|thread| comment_settled(thread))
                .map(comment),
        );
        items.extend(
            self.pr
                .handed
                .iter()
                .filter(|change| change_settled(change))
                .map(change),
        );
        items
    }

    fn is_call(&self, id: &str) -> bool {
        self.pr
            .settle
            .findings
            .get(id)
            .is_some_and(|line| line.kind == SettleKind::Call)
    }

    fn findings(&self, wanted: impl Fn(&ListedFinding) -> bool) -> Vec<Item> {
        if !self.listed() {
            return Vec::new();
        }
        let Some(review) = &self.pr.review else {
            return Vec::new();
        };
        self.critical_first(review.findings.iter().filter(|finding| wanted(finding)))
    }

    pub(crate) fn found(&self) -> Vec<Item> {
        self.critical_first(self.pr.found_findings().into_iter())
    }

    fn critical_first<'v>(&self, found: impl Iterator<Item = &'v ListedFinding>) -> Vec<Item> {
        let critical = |finding: &&ListedFinding| finding.severity.as_deref() == Some("critical");
        let (first, rest): (Vec<&ListedFinding>, Vec<&ListedFinding>) = found.partition(critical);
        let all = first.into_iter().chain(rest);
        all.map(|finding| self.finding(finding)).collect()
    }

    fn finding(&self, found: &ListedFinding) -> Item {
        let id = found.id.clone();
        let severity = found.severity.as_deref().unwrap_or("");
        let problem = found.problem.as_deref().unwrap_or("");
        let own = found.title.as_deref().unwrap_or("");
        let title = if own.is_empty() {
            first_sentence(first_line(problem))
        } else {
            own
        };
        let mark = match severity {
            "critical" => RowMark::Crit,
            "major" => RowMark::Major,
            _ => RowMark::Minor,
        };
        let area = found.area.as_deref().unwrap_or("");
        let file = found.file.as_deref().unwrap_or("");
        let place = match area {
            "" if file.is_empty() => "the PR".to_string(),
            "" => at(file, found.line),
            described => described.to_string(),
        };
        Item {
            severity: severity.to_string(),
            existing: already_there(found),
            place,
            call: self.is_call(&id),
            criterion: found.ac.clone(),
            described: found.area.clone(),
            ..Item::new("finding", id, mark, title.to_string())
        }
    }

    fn comments(&self) -> Vec<Item> {
        self.pr.open_comments().into_iter().map(comment).collect()
    }

    pub(crate) fn changes(&self) -> Vec<Item> {
        let rides = |change: &HandedChange| self.rides(change);
        self.pr
            .handed
            .iter()
            .filter(|change| change.open && !rides(change))
            .map(change)
            .collect()
    }

    fn rides(&self, change: &HandedChange) -> bool {
        !change.finding.is_empty()
            && self
                .findings(unmarked)
                .iter()
                .any(|found| found.id == change.finding)
    }

    fn checks(&self) -> Vec<Item> {
        self.pr.ci.failing.iter().map(check).collect()
    }

    fn conflict(&self) -> Option<Item> {
        let behind = self.pr.behind_main.as_ref()?;
        if !behind.conflicts {
            return None;
        }
        let branch = if behind.branch.is_empty() {
            "main"
        } else {
            behind.branch.as_str()
        };
        let title = format!("Conflicts with {branch}");
        Some(Item::new(
            "conflict",
            "conflict".to_string(),
            RowMark::Conflict,
            title,
        ))
    }

    pub(crate) fn conflict_files(&self) -> &'a [String] {
        self.pr
            .0
            .conflict
            .as_ref()
            .map_or(&[], |part| part.files.as_slice())
    }
}

fn change_settled(change: &HandedChange) -> bool {
    change.closed.as_deref().is_some_and(|s| !s.is_empty()) || change.done.is_some()
}

fn comment(thread: &ReviewerThread) -> Item {
    let id = thread
        .label
        .as_deref()
        .filter(|l| !l.is_empty())
        .unwrap_or(&thread.id)
        .to_string();
    let by = thread.by.as_str();
    let words = if thread.words.is_empty() {
        first_line(
            thread
                .comments
                .first()
                .map_or("", |comment| comment.text.as_str()),
        )
    } else {
        thread.words.as_str()
    };
    let asked = thread
        .said
        .as_ref()
        .is_some_and(|said| said.state == "your call")
        && !thread.answered;
    Item {
        who: by.to_string(),
        words: words.to_string(),
        call: asked,
        ..Item::new("comment", id, RowMark::Comment, format!("{by}: “{words}”"))
    }
}

fn change(handed: &HandedChange) -> Item {
    Item::new(
        "change",
        handed.id.clone(),
        RowMark::Comment,
        first_line(&handed.what).to_string(),
    )
}

fn check(failed: &FailingCheck) -> Item {
    let name = failed.name.as_str();
    Item {
        soft: !failed.required,
        ..Item::new(
            "check",
            format!("check:{name}"),
            if failed.required {
                RowMark::Check
            } else {
                RowMark::CheckSoft
            },
            format!("{name} failed"),
        )
    }
}

fn at(path: &str, line: Option<u32>) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match line.filter(|n| *n > 0) {
        Some(line) => format!("{name}:{line}"),
        None => name.to_string(),
    }
}

pub(crate) fn first_line(words: &str) -> &str {
    words.trim().lines().next().unwrap_or("").trim()
}

fn first_sentence(line: &str) -> &str {
    let mut chars = line.char_indices().peekable();
    while let Some((at, mark)) = chars.next() {
        let ends = matches!(mark, '.' | '!' | '?');
        if ends && chars.peek().is_none_or(|(_, next)| next.is_whitespace()) {
            return &line[..at + mark.len_utf8()];
        }
    }
    line
}
