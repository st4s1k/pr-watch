use std::collections::HashSet;

use prw_answers::mineparts::{
    CardFold, FoldLine, FoldOwner, FoldPress, FoldRow, PressAsk, SoftFold,
};
use prw_answers::myprs::RowMark;
use prw_types::capital::capital;
use serde_json::Value;

use crate::mineentry::{list, short, text, truthy, Entry};
use crate::mineitems::{js_string, Item, MineItems};
use crate::mineopens::row_body;
use crate::mineowners::{Group, Groups};
use crate::pageheader::PageHeader;

const NAMES: [&str; 7] = [
    "Review",
    "comments",
    "criteria",
    "waits",
    "questions",
    "checks",
    "your call",
];
const WAITING: [&str; 7] = [
    "wait",
    "after",
    "base",
    "readers",
    "fixed",
    "reviewing",
    "approval",
];
const SAID: [&str; 2] = ["go", "afterClosed"];
pub(crate) const SESSION_CALL: &str = "sessioncall";

type Own<'a> = &'a dyn Fn(Option<&str>, &dyn Fn(&Item) -> bool) -> Vec<Line>;

struct Line {
    point: i64,
    item: Item,
    group: Option<usize>,
    owner: String,
    begin: bool,
    again: Option<FoldPress>,
    act: String,
}

pub struct MineFold<'a> {
    pr: Entry<'a>,
    header: Option<&'a PageHeader>,
    now: i64,
}

impl<'a> MineFold<'a> {
    pub fn of(pr: &'a Value, header: &'a PageHeader, now: i64) -> Option<CardFold> {
        let fold = MineFold {
            pr: Entry(pr),
            header: Some(header),
            now,
        };
        truthy(&pr["ready"]).then(|| fold.draw())
    }

    pub(crate) fn review_rows(pr: &'a Value, now: i64) -> Vec<FoldRow> {
        let fold = MineFold {
            pr: Entry(pr),
            header: None,
            now,
        };
        let tool = Groups::of(pr, now);
        let found = MineItems::of(pr).found().into_iter();
        found.map(|item| fold.review_row(item, &tool)).collect()
    }

    fn review_row(&self, mut item: Item, tool: &Groups) -> FoldRow {
        item.title = format!("{} · {}", item.title, item.place);
        let part = format!("review {}", item.id);
        let owner = FoldOwner {
            kind: "plain".into(),
            said: if item.existing {
                "Already there".into()
            } else {
                String::new()
            },
            ..FoldOwner::default()
        };
        let mut row = self.row(&Line::of(item, None), &[], tool, false);
        row.part = part;
        row.owner = owner;
        row
    }

    fn draw(&self) -> CardFold {
        let line = &self.pr["ready"]["line"];
        let groups = Groups::of(self.pr.0, self.now);
        let told = groups.groups();
        let heads: Vec<String> = list(&self.pr["ready"]["headsUp"])
            .iter()
            .map(|head| text(head).to_string())
            .collect();
        let soft = groups.not_required();
        let state = text(&line["state"]);
        let lines = if state == "ready" {
            Vec::new()
        } else {
            self.lines(&told, &groups)
        };
        let mine = |at: usize| self.row(&lines[at], &told, &groups, true);
        let rows: Vec<FoldRow> = (0..lines.len()).map(mine).collect();
        let green = if state == "ready" {
            String::new()
        } else {
            self.green(&lines, soft.len())
        };
        let asked: Vec<String> = list(&line["asked"])
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        CardFold {
            line: FoldLine {
                state: state.to_string(),
                left: line["left"].as_u64(),
                checks: truthy(&line["checks"]),
                say: text(&line["say"]).to_string(),
                asked,
            },
            rows,
            green,
            heads,
            soft: self.soft(&soft, &groups),
        }
    }

    fn lines(&self, groups: &[Group], tool: &Groups) -> Vec<Line> {
        let own = |kind: Option<&str>, keep: &dyn Fn(&Item) -> bool| -> Vec<Line> {
            let found = groups
                .iter()
                .enumerate()
                .flat_map(|(at, group)| group.items.iter().map(move |item| (at, item)));
            let wanted =
                found.filter(|(_, item)| kind.is_none_or(|kind| item.kind == kind) && keep(item));
            wanted
                .map(|(at, item)| Line::of(item.clone(), Some(at)))
                .collect()
        };
        let yours = tool.yours();
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        for point in list(&self.pr["ready"]["line"]["items"]) {
            let kind = text(&point["kind"]);
            let number = point["point"].as_i64().unwrap_or(0);
            let made = if yours && kind == "calls" {
                vec![Self::call_row(point)]
            } else {
                self.points_rows(kind, point, &own)
            };
            for mut line in made {
                line.point = number;
                if seen.insert(format!("{}:{}", line.item.kind, line.item.id)) {
                    lines.push(line);
                }
            }
        }
        lines
    }

    fn points_rows(&self, kind: &str, point: &Value, own: Own) -> Vec<Line> {
        let criterion = |item: &Item| {
            js_string(&item.criterion) == js_string(&point["ac"]) && !truthy(&item.described)
        };
        let by = if kind == "gap" {
            own(Some("finding"), &criterion)
        } else {
            Vec::new()
        };
        let named = !by.is_empty();
        let found: Vec<Line> = match kind {
            _ if named => by.into_iter().filter(|line| !line.item.call).collect(),
            "findings" => own(Some("finding"), &|item| !item.call && !item.existing),
            "comments" => own(Some("comment"), &|item| !item.call),
            "failing" => own(Some("check"), &|item| !item.soft),
            "conflict" => own(Some("conflict"), &|_| true),
            "calls" => own(None, &|item| item.call),
            "change" => own(Some("change"), &|_| true),
            _ => Vec::new(),
        };
        match named || !found.is_empty() {
            true => found,
            false if kind == "calls" => vec![Self::call_row(point)],
            false => vec![self.ready_row(point)],
        }
    }

    fn ready_row(&self, point: &Value) -> Line {
        let kind = text(&point["kind"]);
        let fixed = kind == "fixed";
        let owner = if fixed {
            "the review"
        } else {
            text(&point["owner"])
        };
        let say = text(&point["say"]);
        let ends = format!(" · {}", text(&point["owner"]));
        let bare = say.strip_suffix(ends.as_str()).unwrap_or(say);
        let words = match (fixed, text(&point["short"])) {
            (true, _) => say.split(" · ").next().unwrap_or(say),
            (false, "") => bare,
            (false, short) => short,
        };
        let waiting = WAITING.contains(&kind);
        let act = text(&point["act"]);
        let again = press_of(&point["again"]);
        let pressed = again.is_some();
        let claimed = truthy(&self.pr["ticketClaim"]);
        let title = match (
            !claimed && text(&point["owner"]) == "you" && !act.is_empty() && !pressed,
            SAID.contains(&kind),
        ) {
            (true, false) => format!("{words}: {act}"),
            _ => words.to_string(),
        };
        let number = point["point"].as_i64().unwrap_or(0);
        let id = if truthy(&point["ac"]) {
            format!("{kind}-{}", js_string(&point["ac"]))
        } else {
            format!("{kind}-{say}")
        };
        let mark = if kind == "running" {
            RowMark::Run
        } else if waiting {
            RowMark::Wait
        } else {
            RowMark::Act
        };
        let item = Item {
            call: kind == SESSION_CALL || (kind == "go" && owner == "you"),
            ..Item::new(kind, id, mark, title)
        };
        Line {
            point: number,
            item,
            group: None,
            owner: owner.to_string(),
            begin: false,
            again,
            act: if pressed {
                act.to_string()
            } else {
                String::new()
            },
        }
    }

    fn call_row(point: &Value) -> Line {
        let say = text(&point["say"]);
        let ends = format!(" · {}", text(&point["owner"]));
        let bare = say.strip_suffix(ends.as_str()).unwrap_or(say);
        let title = bare.to_string();
        let number = point["point"].as_i64().unwrap_or(0);
        let item = Item {
            call: true,
            ..Item::new("ended", "ended".to_string(), RowMark::Act, title)
        };
        Line {
            point: number,
            item,
            group: None,
            owner: "you".to_string(),
            begin: true,
            again: None,
            act: String::new(),
        }
    }

    fn green(&self, lines: &[Line], not_required: usize) -> String {
        let mut open: HashSet<i64> = lines.iter().map(|line| line.point).collect();
        open.extend(
            list(&self.pr["ready"]["missing"])
                .iter()
                .filter_map(|point| point["point"].as_i64()),
        );
        let has_findings = !MineItems::of(self.pr.0).found().is_empty();
        let clear = NAMES.iter().enumerate().filter(|(at, _)| {
            let number = i64::try_from(*at).unwrap_or(i64::MAX) + 1;
            !open.contains(&number)
                && (*at != 0 || !has_findings)
                && (*at != 5 || not_required == 0)
        });
        let names: Vec<&str> = clear.map(|(_, name)| *name).collect();
        if names.is_empty() {
            return String::new();
        }
        format!("{}: clear", capital(&names.join(", ")))
    }

    fn soft(&self, soft: &[Item], groups: &Groups) -> Option<SoftFold> {
        if soft.is_empty() {
            return None;
        }
        let passed = self.pr["ci"]["passed"].as_i64().unwrap_or(0);
        let count = soft.len();
        let plural = if count == 1 { "" } else { "s" };
        let rows: Vec<FoldRow> = soft
            .iter()
            .map(|item| {
                let line = Line::of(item.clone(), None);
                self.row(&line, &[], groups, true)
            })
            .collect();
        Some(SoftFold {
            summary: format!("{count} optional check{plural} failed · {passed} passed"),
            rows,
        })
    }

    fn row(&self, line: &Line, groups: &[Group], tool: &Groups, with_body: bool) -> FoldRow {
        let item = &line.item;
        let opens = with_body
            .then(|| {
                self.header
                    .and_then(|header| row_body(self.pr.0, header, self.now, &item.kind, &item.id))
            })
            .flatten();
        FoldRow {
            id: item.id.clone(),
            kind: item.kind.clone(),
            mark: item.mark,
            severity: Some(item.severity.clone()),
            title: item.title.clone(),
            who: item.who.clone(),
            words: item.words.clone(),
            call: item.call,
            body: opens.is_some(),
            part: self.part(item),
            owner: self.owner(line, groups, tool),
            opens,
        }
    }

    fn part(&self, item: &Item) -> String {
        let mut part = format!("row {}", item.id);
        if item.call {
            for thread in self.pr.open_comments() {
                part.push(' ');
                part.push_str(text(&thread["id"]));
            }
        }
        part
    }

    fn owner(&self, line: &Line, groups: &[Group], tool: &Groups) -> FoldOwner {
        let item = &line.item;
        if item.soft {
            return FoldOwner {
                kind: "soft".into(),
                ..FoldOwner::default()
            };
        }
        if truthy(&self.pr["ticketClaim"]) {
            let name = text(&self.pr["ticketClaim"]["name"]).to_string();
            return FoldOwner {
                kind: "plain".into(),
                name: name.clone(),
                said: name,
                ..FoldOwner::default()
            };
        }
        let group = line.group.map(|at| &groups[at]);
        let tell = &self.pr["thread"]["tell"];
        let you = group.map_or(line.owner == "you", |group| group.key == "you");
        let name = match group {
            Some(group) => group.who.as_str(),
            None if you => "You",
            None => line.owner.as_str(),
        };
        let live = group.map_or("", |group| group.live.as_str());
        let said = if live.is_empty() {
            name.to_string()
        } else {
            format!("{name} · {live}")
        };
        let named = truthy(tell) && truthy(&tell["name"]);
        let repo = text(&self.pr["repo"]);
        let told = match group {
            Some(group) => group.told,
            None => named && line.owner == short(text(&tell["name"]), repo),
        };
        if told && truthy(tell) {
            let facts = groups
                .iter()
                .find(|group| group.told)
                .map(|group| group.facts.clone());
            let lives = list(&self.pr["live"]).iter().map(|one| text(&one["text"]));
            let parts = facts
                .unwrap_or_default()
                .into_iter()
                .chain(std::iter::once(item.clock.clone()))
                .chain(lives.map(str::to_string));
            let title: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
            return FoldOwner {
                kind: "told".into(),
                name: name.to_string(),
                said,
                title: title.join(" · "),
                ..FoldOwner::default()
            };
        }
        if line.begin {
            let holds = text(&tell["holds"]).to_string();
            return FoldOwner {
                kind: "call".into(),
                name: name.to_string(),
                said,
                start: tool.no_session(),
                holds,
                act: Some(String::new()),
                ..FoldOwner::default()
            };
        }
        if line.again.is_some() {
            return FoldOwner {
                kind: "call".into(),
                name: name.to_string(),
                said,
                again: line.again.clone(),
                act: Some(line.act.clone()),
                ..FoldOwner::default()
            };
        }
        if you {
            return FoldOwner {
                kind: "you".into(),
                name: "You".into(),
                said,
                ..FoldOwner::default()
            };
        }
        let kind = match group {
            Some(group) if group.key.starts_with("s:") => "session",
            _ => "plain",
        };
        FoldOwner {
            kind: kind.into(),
            name: name.to_string(),
            said,
            ..FoldOwner::default()
        }
    }
}

fn press_of(value: &Value) -> Option<FoldPress> {
    value.is_object().then(|| FoldPress {
        word: text(&value["do"]).to_string(),
        words: text(&value["words"]).to_string(),
        tip: text(&value["tip"]).to_string(),
        ask: value["ask"].is_object().then(|| PressAsk {
            title: text(&value["ask"]["title"]).to_string(),
            sub: text(&value["ask"]["sub"]).to_string(),
        }),
    })
}

impl Line {
    fn of(item: Item, group: Option<usize>) -> Line {
        Line {
            point: 0,
            item,
            group,
            owner: String::new(),
            begin: false,
            again: None,
            act: String::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/minefold.rs"]
mod tests;
