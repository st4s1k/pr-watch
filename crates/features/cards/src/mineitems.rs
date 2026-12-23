use prw_answers::myprs::RowMark;
use serde_json::Value;

use crate::mineentry::{already_there, comment_settled, list, text, truthy, unmarked, Entry};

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
    pub criterion: Value,
    pub described: Value,
    pub owner: Value,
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
            criterion: Value::Null,
            described: Value::Null,
            owner: Value::Null,
            clock: String::new(),
        }
    }
}

pub(crate) struct MineItems<'a> {
    pr: Entry<'a>,
}

impl<'a> MineItems<'a> {
    pub(crate) fn of(pr: &'a Value) -> MineItems<'a> {
        MineItems { pr: Entry(pr) }
    }

    fn listed(&self) -> bool {
        truthy(&self.pr["review"]) && self.pr["background"]["phase"] != "reviewing"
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
        let threads = list(&self.pr["fromReviewers"]["threads"]).iter();
        items.extend(
            threads
                .filter(|thread| comment_settled(thread))
                .map(comment),
        );
        let handed = list(&self.pr["handed"]).iter();
        items.extend(handed.filter(|change| change_settled(change)).map(change));
        items
    }

    fn is_call(&self, id: &str) -> bool {
        self.pr["settle"]["findings"][id]["kind"] == "call"
    }

    fn findings(&self, wanted: impl Fn(&Value) -> bool) -> Vec<Item> {
        if !self.listed() {
            return Vec::new();
        }
        let found = list(&self.pr["review"]["findings"]).iter();
        self.critical_first(found.filter(|finding| wanted(finding)))
    }

    pub(crate) fn found(&self) -> Vec<Item> {
        self.critical_first(self.pr.found_findings().into_iter())
    }

    fn critical_first<'v>(&self, found: impl Iterator<Item = &'v Value>) -> Vec<Item> {
        let critical = |finding: &&Value| finding["severity"] == "critical";
        let (first, rest): (Vec<&Value>, Vec<&Value>) = found.partition(critical);
        let all = first.into_iter().chain(rest);
        all.map(|finding| self.finding(finding)).collect()
    }

    fn finding(&self, found: &Value) -> Item {
        let id = js_string(&found["id"]);
        let (severity, problem) = (text(&found["severity"]), text(&found["problem"]));
        let own = text(&found["title"]);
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
        let place = match text(&found["where"]) {
            "" if text(&found["file"]).is_empty() => "the PR".to_string(),
            "" => at(text(&found["file"]), &found["line"]),
            described => described.to_string(),
        };
        Item {
            severity: severity.to_string(),
            existing: already_there(found),
            place,
            call: self.is_call(&id),
            criterion: found["ac"].clone(),
            described: found["where"].clone(),
            ..Item::new("finding", id, mark, title.to_string())
        }
    }

    fn comments(&self) -> Vec<Item> {
        self.pr.open_comments().into_iter().map(comment).collect()
    }

    pub(crate) fn changes(&self) -> Vec<Item> {
        let rides = |change: &Value| self.rides(change);
        let handed = list(&self.pr["handed"])
            .iter()
            .filter(|change| open_change(change));
        let handed = handed.filter(|change| !rides(change));
        handed.map(change).collect()
    }

    fn rides(&self, change: &Value) -> bool {
        let finding = js_string(&change["finding"]);
        let open = |found: &Item| found.id == finding;
        truthy(&change["finding"]) && self.findings(unmarked).iter().any(open)
    }

    fn checks(&self) -> Vec<Item> {
        list(&self.pr["ci"]["failing"]).iter().map(check).collect()
    }

    fn conflict(&self) -> Option<Item> {
        let behind = &self.pr["behindMain"];
        if !truthy(&behind["conflicts"]) {
            return None;
        }
        let branch = match text(&behind["branch"]) {
            "" => "main",
            named => named,
        };
        let title = format!("Conflicts with {branch}");
        Some(Item::new(
            "conflict",
            "conflict".to_string(),
            RowMark::Conflict,
            title,
        ))
    }

    pub(crate) fn conflict_files(&self) -> &'a [Value] {
        list(&self.pr.0["conflict"]["files"])
    }
}

fn open_change(change: &Value) -> bool {
    truthy(&change["open"])
}

fn change_settled(change: &Value) -> bool {
    truthy(&change["closed"]) || truthy(&change["done"])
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
    let words = if said.is_empty() {
        first_line(text(
            &list(&thread["comments"]).first().unwrap_or(&Value::Null)["text"],
        ))
    } else {
        said
    };
    let asked = (&thread["said"]["state"] == "your call") && !truthy(&thread["answered"]);
    Item {
        who: by.to_string(),
        words: words.to_string(),
        call: asked,
        ..Item::new("comment", id, RowMark::Comment, format!("{by}: “{words}”"))
    }
}

fn change(handed: &Value) -> Item {
    Item::new(
        "change",
        js_string(&handed["id"]),
        RowMark::Comment,
        first_line(text(&handed["what"])).to_string(),
    )
}

fn check(failed: &Value) -> Item {
    let required = truthy(&failed["required"]);
    let name = text(&failed["name"]);
    Item {
        soft: !required,
        ..Item::new(
            "check",
            format!("check:{name}"),
            if required {
                RowMark::Check
            } else {
                RowMark::CheckSoft
            },
            format!("{name} failed"),
        )
    }
}

pub(crate) fn js_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn at(path: &str, line: &Value) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    if truthy(line) {
        format!("{name}:{}", js_string(line))
    } else {
        name.to_string()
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
