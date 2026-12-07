use serde_json::Value;

use crate::mineentry::{already_there, list, text, truthy, Entry};

const NO_LINE: [(&str, &str); 2] = [("conversation", "conversation"), ("review", "a review")];

#[derive(Clone, Default)]
pub(crate) struct ItemAge {
    pub fresh: bool,
    pub existing: bool,
}

#[derive(Clone)]
pub(crate) struct Item {
    pub kind: String,
    pub id: String,
    pub reference: String,
    pub mark: &'static str,
    pub severity: String,
    pub title: String,
    pub age: ItemAge,
    pub place: String,
    pub call: bool,
    pub soft: bool,
    pub who: String,
    pub words: String,
    pub problem: String,
    pub criterion: Value,
    pub described: Value,
    pub owner: Value,
    pub clock: Value,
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
            age: ItemAge::default(),
            place: String::new(),
            call: false,
            soft: false,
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
        let mut items = self.findings();
        items.extend(self.comments());
        items.extend(self.changes());
        items.extend(self.checks());
        items.extend(self.conflict());
        items
    }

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

    fn is_call(&self, id: &str) -> bool {
        self.pr["settle"]["findings"][id]["kind"] == "call"
    }

    fn every_finding(&self) -> Vec<Item> {
        if !self.listed() {
            return Vec::new();
        }
        self.critical_first(list(&self.pr["review"]["findings"]).iter())
    }

    pub(crate) fn found(&self) -> Vec<Item> {
        self.critical_first(self.pr.found_findings().into_iter())
    }

    fn critical_first<'v>(&self, found: impl Iterator<Item = &'v Value>) -> Vec<Item> {
        let critical = |finding: &&Value| finding["severity"] == "critical";
        let (first, rest): (Vec<&Value>, Vec<&Value>) = found.partition(critical);
        let item = |finding: &Value| Item {
            word: text(&finding["mark"]).to_string(),
            ..self.finding(finding)
        };
        first.into_iter().chain(rest).map(item).collect()
    }

    fn findings(&self) -> Vec<Item> {
        let mut items = self.every_finding();
        items.retain(|item| !has_word(item));
        items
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
            age: ItemAge {
                fresh: truthy(&self.pr["review"]["previousHead"]) && found["since"] == "new",
                existing: already_there(found),
            },
            place: or_the_pr(place),
            call: self.is_call(&id),
            problem: problem.to_string(),
            criterion: found["ac"].clone(),
            described: found["where"].clone(),
            ..Item::new("finding", id, mark, title.to_string())
        }
    }

    fn comments(&self) -> Vec<Item> {
        self.pr.open_comments().into_iter().map(comment).collect()
    }

    fn changes(&self) -> Vec<Item> {
        let open = |change: &&Value| !truthy(&change["done"]) && !truthy(&change["closed"]);
        let rides = |change: &Value| self.rides(change);
        let handed = list(&self.pr["handed"]).iter().filter(open);
        let handed = handed.filter(|change| !rides(change));
        handed.map(change).collect()
    }

    fn rides(&self, change: &Value) -> bool {
        let finding = js_string(&change["finding"]);
        let open = |found: &Item| found.id == finding;
        truthy(&change["finding"]) && self.findings().iter().any(open)
    }

    pub(crate) fn riders(&self, id: &str) -> Vec<&'a Value> {
        let open = |change: &&Value| !truthy(&change["done"]) && !truthy(&change["closed"]);
        let named = |change: &&Value| js_string(&change["finding"]) == id && self.rides(change);
        list(&self.pr.0["handed"])
            .iter()
            .filter(open)
            .filter(named)
            .collect()
    }

    fn checks(&self) -> Vec<Item> {
        list(&self.pr["ci"]["failing"]).iter().map(check).collect()
    }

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
        let title = if truthy(&self.pr["unpushed"]) {
            "Conflict solved, not pushed yet".to_string()
        } else {
            format!("Conflicts with {branch}")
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

fn thread_word(thread: &Value) -> &str {
    match text(&thread["mark"]) {
        "" if truthy(&thread["resolved"]) => "resolved",
        "" if truthy(&thread["noted"]) => "not changed",
        "" if truthy(&thread["answered"]) => "answered",
        mark => mark,
    }
}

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
    let words = if said.is_empty() {
        first_line(text(
            &list(&thread["comments"]).first().unwrap_or(&Value::Null)["text"],
        ))
    } else {
        said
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
        reference: if label.is_empty() {
            "comment".to_string()
        } else {
            label.to_string()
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
    let failing = if test.is_empty() {
        String::new()
    } else {
        format!(": {test}")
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

fn at(file: &str, line: &Value) -> String {
    match (file.is_empty(), truthy(line)) {
        (true, _) => String::new(),
        (false, true) => format!("{}:{}", base(file), js_string(line)),
        (false, false) => base(file).to_string(),
    }
}

fn or_the_pr(place: String) -> String {
    if place.is_empty() {
        "the PR".to_string()
    } else {
        place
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
