//! The open items of an opened My PRs card, one shape for every kind: the review's findings (critical first, only
//! while no review runs), the teammates' open comments, the changes handed to a session, the failing checks and the
//! conflict with the base branch. Worked out here from the card's entry of `myPrs`; `mineowners` gives each to its
//! owner and `minefold` draws them as the Not ready fold's rows.
use serde_json::Value;

use crate::mineentry::{list, text, truthy, Entry};

const NO_LINE: [(&str, &str); 2] = [("conversation", "conversation"), ("review", "a review")];

/// One open item. Every text is plain: the page escapes it.
#[derive(Clone)]
pub(crate) struct Item {
    /// "finding", "comment", "change", "check" or "conflict"; a ready point's own kind in the fold.
    pub kind: String,
    /// Its owner's key in `thread.owners`.
    pub id: String,
    /// What its caret's label calls it.
    pub reference: String,
    /// Its mark: crit, major, minor, comment, check, check-soft or conflict.
    pub mark: &'static str,
    pub severity: String,
    pub title: String,
    pub fresh: bool,
    pub place: String,
    /// It waits for your call.
    pub call: bool,
    /// A failing check nothing requires.
    pub soft: bool,
    pub existing: bool,
    /// A comment's author and words: the row shows "lena: words".
    pub who: String,
    pub words: String,
    /// A finding's own problem, for its Ask ›.
    pub problem: String,
    /// A finding's criterion and its place on the description or title, as the review wrote them.
    pub criterion: Value,
    pub described: Value,
    /// Who owns it now (`thread.owners[id]`), null when nobody.
    pub owner: Value,
    /// Its own clock when it differs from its group's, else null.
    pub clock: Value,
    /// What settled it, for a settled item: the finding's mark, the thread's state, the change's end. Empty while open.
    pub word: String,
}

impl Item {
    pub(crate) fn new(kind: &str, id: String, mark: &'static str, title: String) -> Item {
        Item {
            kind: kind.to_string(),
            reference: id.clone(),
            id,
            mark,
            severity: String::new(),
            title,
            fresh: false,
            place: String::new(),
            call: false,
            soft: false,
            existing: false,
            who: String::new(),
            words: String::new(),
            problem: String::new(),
            criterion: Value::Null,
            described: Value::Null,
            owner: Value::Null,
            clock: Value::Null,
            word: String::new(),
        }
    }
}

/// The open items of one entry of `myPrs`.
pub(crate) struct MineItems<'a> {
    pr: Entry<'a>,
}

impl<'a> MineItems<'a> {
    pub(crate) fn of(pr: &'a Value) -> MineItems<'a> {
        MineItems { pr: Entry(pr) }
    }

    /// A review's findings show while none runs.
    fn listed(&self) -> bool {
        truthy(&self.pr["review"]) && self.pr["background"]["phase"] != "reviewing"
    }

    /// The open items in the card's order, the failing checks nothing requires among them (`soft`).
    pub(crate) fn open(&self) -> Vec<Item> {
        let mut items = self.findings();
        items.extend(self.comments());
        items.extend(self.changes());
        items.extend(self.checks());
        items.extend(self.conflict());
        items
    }

    /// The settled items in the card's order, each with what settled it: the marked findings (critical first, only
    /// while no review runs), the teammates' threads with a word and the changes done or closed.
    pub(crate) fn settled(&self) -> Vec<Item> {
        let mut items: Vec<Item> = self.every_finding().into_iter().filter(has_word).collect();
        let threads = list(&self.pr["fromReviewers"]["threads"]);
        items.extend(threads.iter().filter_map(|thread| {
            let word = thread_word(thread);
            (!word.is_empty()).then(|| Item {
                word: word.to_string(),
                ..comment(thread)
            })
        }));
        let ended = list(&self.pr["handed"]).iter().filter_map(|handed| {
            let word = change_word(handed);
            (!word.is_empty()).then(|| Item {
                word,
                ..change(handed)
            })
        });
        items.extend(ended);
        items
    }

    /// Whether a finding of this card is a call: its settle line says so.
    fn is_call(&self, id: &str) -> bool {
        self.pr["settle"]["findings"][id]["kind"] == "call"
    }

    /// The review's findings, critical first, each with its mark as its word: none while a review runs.
    fn every_finding(&self) -> Vec<Item> {
        if !self.listed() {
            return Vec::new();
        }
        let found = list(&self.pr["review"]["findings"]);
        let critical = |finding: &&Value| finding["severity"] == "critical";
        let (first, rest): (Vec<&Value>, Vec<&Value>) = found.iter().partition(critical);
        let item = |finding: &Value| Item {
            word: text(&finding["mark"]).to_string(),
            ..self.finding(finding)
        };
        first.into_iter().chain(rest).map(item).collect()
    }

    /// The review's open findings, critical first.
    fn findings(&self) -> Vec<Item> {
        let mut items = self.every_finding();
        items.retain(|item| !has_word(item));
        items
    }

    fn finding(&self, found: &Value) -> Item {
        let id = js_string(&found["id"]);
        let (severity, problem) = (text(&found["severity"]), text(&found["problem"]));
        let own = text(&found["title"]);
        let title = match own.is_empty() {
            true => first_sentence(first_line(problem)),
            false => own,
        };
        let mark = match severity {
            "critical" => "crit",
            "major" => "major",
            _ => "minor",
        };
        let place = match text(&found["where"]) {
            "" => at(text(&found["file"]), &found["line"]),
            described => described.to_string(),
        };
        Item {
            reference: id.clone(),
            severity: severity.to_string(),
            fresh: truthy(&self.pr["review"]["previousHead"]) && found["since"] == "new",
            place: or_the_pr(place),
            call: self.is_call(&id),
            existing: truthy(&found["existing"]),
            problem: problem.to_string(),
            criterion: found["ac"].clone(),
            described: found["where"].clone(),
            ..Item::new("finding", id, mark, title.to_string())
        }
    }

    /// The teammates' threads nobody settled.
    fn comments(&self) -> Vec<Item> {
        self.pr.open_comments().into_iter().map(comment).collect()
    }

    /// The changes handed to a session that are not done or closed, and do not ride with an open finding.
    fn changes(&self) -> Vec<Item> {
        let open = |change: &&Value| !truthy(&change["done"]) && !truthy(&change["closed"]);
        let rides = |change: &Value| self.rides(change);
        let handed = list(&self.pr["handed"]).iter().filter(open);
        let handed = handed.filter(|change| !rides(change));
        handed.map(change).collect()
    }

    /// A change handed for a finding that is still open goes inside that finding.
    fn rides(&self, change: &Value) -> bool {
        let finding = js_string(&change["finding"]);
        let open = |found: &Item| found.id == finding;
        truthy(&change["finding"]) && self.findings().iter().any(open)
    }

    /// The changes handed for finding `id` that are not done or closed: they ride inside that finding.
    pub(crate) fn riders(&self, id: &str) -> Vec<&'a Value> {
        let open = |change: &&Value| !truthy(&change["done"]) && !truthy(&change["closed"]);
        let named = |change: &&Value| js_string(&change["finding"]) == id && self.rides(change);
        list(&self.pr.0["handed"])
            .iter()
            .filter(open)
            .filter(named)
            .collect()
    }

    /// The failing checks, required first as the status lists them.
    fn checks(&self) -> Vec<Item> {
        list(&self.pr["ci"]["failing"]).iter().map(check).collect()
    }

    /// In conflict with its base: one item, yours.
    fn conflict(&self) -> Option<Item> {
        let behind = &self.pr["behindMain"];
        if !truthy(&behind["conflicts"]) {
            return None;
        }
        let files = self.conflict_files();
        let branch = match text(&behind["branch"]) {
            "" => "main",
            named => named,
        };
        let title = match truthy(&self.pr["unpushed"]) {
            true => "Conflict solved, not pushed yet".to_string(),
            false => format!("Conflicts with {branch}"),
        };
        let place = match files {
            [] => String::new(),
            [only] => base(text(only)).to_string(),
            many => format!("{} files", many.len()),
        };
        Some(Item {
            reference: branch.to_string(),
            place,
            ..Item::new("conflict", "conflict".to_string(), "conflict", title)
        })
    }

    /// The files a conflict names: the rebase's try at this head and this main, else the conflict check's trial merge.
    pub(crate) fn conflict_files(&self) -> &'a [Value] {
        let (behind, rebase) = (&self.pr.0["behindMain"], &self.pr.0["rebase"]);
        let main = text(&behind["main"]);
        let ours = rebase["why"] == "conflicts" && text(&rebase["main"]).starts_with(main);
        if !main.is_empty() && truthy(rebase) && ours {
            return list(&rebase["files"]);
        }
        list(&self.pr.0["conflict"]["files"])
    }
}

fn has_word(item: &Item) -> bool {
    !item.word.is_empty()
}

/// A thread's word once it is settled: its mark, else resolved, not changed or answered; empty while it is open.
fn thread_word(thread: &Value) -> &str {
    match text(&thread["mark"]) {
        "" if truthy(&thread["resolved"]) => "resolved",
        "" if truthy(&thread["noted"]) => "not changed",
        "" if truthy(&thread["answered"]) => "answered",
        mark => mark,
    }
}

/// A handed change's word once it ends: how it was closed, else done, or pushed once Auto-push carried it.
fn change_word(handed: &Value) -> String {
    if truthy(&handed["closed"]) {
        return js_string(&handed["closed"]);
    }
    match (truthy(&handed["done"]), truthy(&handed["done"]["pushed"])) {
        (true, true) => "pushed",
        (true, false) => "done",
        _ => "",
    }
    .to_string()
}

fn comment(thread: &Value) -> Item {
    let label = text(&thread["label"]);
    let id = if label.is_empty() {
        js_string(&thread["id"])
    } else {
        label.to_string()
    };
    let by = text(&thread["by"]);
    let said = text(&thread["words"]);
    let words = match said.is_empty() {
        true => first_line(text(
            &list(&thread["comments"]).first().unwrap_or(&Value::Null)["text"],
        )),
        false => said,
    };
    let place = match NO_LINE
        .iter()
        .find(|(kind, _)| *kind == text(&thread["kind"]))
    {
        Some((_, said)) => said.to_string(),
        None => or_the_pr(at(text(&thread["path"]), &thread["line"])),
    };
    let asked = (&thread["said"]["state"] == "your call") && !truthy(&thread["answered"]);
    Item {
        reference: match label.is_empty() {
            true => "comment".to_string(),
            false => label.to_string(),
        },
        who: by.to_string(),
        words: words.to_string(),
        place,
        call: asked,
        ..Item::new("comment", id, "comment", format!("{by}: “{words}”"))
    }
}

fn change(handed: &Value) -> Item {
    Item {
        place: "handed".to_string(),
        ..Item::new(
            "change",
            js_string(&handed["id"]),
            "comment",
            first_line(text(&handed["what"])).to_string(),
        )
    }
}

fn check(failed: &Value) -> Item {
    let required = truthy(&failed["required"]);
    let test = text(&failed["found"]["failingTest"]);
    let failing = match test.is_empty() {
        true => String::new(),
        false => format!(": {test}"),
    };
    let name = text(&failed["name"]);
    Item {
        reference: "check".to_string(),
        soft: !required,
        place: if required { "required" } else { "not required" }.to_string(),
        ..Item::new(
            "check",
            format!("check:{name}"),
            if required { "check" } else { "check-soft" },
            format!("{name} failed{failing}"),
        )
    }
}

/// What the page's `String(value)` gives for an id: a number or a text.
pub(crate) fn js_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// "file.rs:12", "file.rs", or "" without a file.
fn at(file: &str, line: &Value) -> String {
    match (file.is_empty(), truthy(line)) {
        (true, _) => String::new(),
        (false, true) => format!("{}:{}", base(file), js_string(line)),
        (false, false) => base(file).to_string(),
    }
}

fn or_the_pr(place: String) -> String {
    match place.is_empty() {
        true => "the PR".to_string(),
        false => place,
    }
}

pub(crate) fn first_line(words: &str) -> &str {
    words.trim().split('\n').next().unwrap_or("").trim()
}

/// Up to the first full stop, question or exclamation mark followed by a space or the end.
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
