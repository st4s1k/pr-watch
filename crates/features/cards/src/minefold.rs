//! The Not ready fold of an opened My PRs card as `prw` works it out: one row per thing that is not green with who acts
//! at the right (a session's name is its menu), one muted line naming the green points, the heads-up lines and a fold
//! of the optional checks that failed (the maintainer, 2026-10-22: "Not ready" followed by one thing it waits for
//! wrongly suggests it'll be ready after that one thing). The ready check says the points and who acts (`pr.ready`);
//! the card's own items (`mineitems`, grouped by `mineowners`) replace a point where they have the thing itself: a
//! finding, a comment, a failing check, the conflict, a handed change, a call. The page only reads it
//! (`mine_fold.html`, the tour's sample).
use std::collections::HashSet;

use serde_json::{json, Value};

use crate::mineentry::{list, short, text, truthy, Entry};
use crate::mineitems::{js_string, Item};
use crate::mineowners::{hover, Group, Groups};

/// The ready check's points 1 to 7, for the green line and a row's label.
const NAMES: [&str; 7] = [
    "Review",
    "comments",
    "criteria",
    "waits",
    "questions",
    "checks",
    "your call",
];
/// A row's label where its point has no name in `NAMES`.
const REFS: [(&str, &str); 2] = [("merge", "Merge"), ("change", "Change")];
/// Nobody to act yet: a muted ring.
const WAITING: [&str; 7] = [
    "wait",
    "after",
    "base",
    "readers",
    "fixed",
    "reviewing",
    "approval",
];
/// Their act is in their body.
const SAID: [&str; 2] = ["go", "afterClosed"];
/// The kinds that open to something: `mineopens` works out each one.
const BODIES: [&str; 12] = [
    "finding",
    "comment",
    "change",
    "check",
    "conflict",
    "ended",
    "wait",
    "go",
    "afterClosed",
    "behind",
    "merge",
    SESSION_CALL,
];
/// The call of a check or conflict session: its row starts open on the session's reason.
pub(crate) const SESSION_CALL: &str = "sessioncall";
const SEVERITY: [(&str, &str); 3] = [
    ("critical", "Critical: the review found a real fault"),
    ("major", "Major: a fault to fix before merge"),
    ("minor", "Minor: a small point, worth fixing"),
];
/// A part of the fold the page keeps: it is open as you left it.
const READY: &str = "ready";
const SOFT: &str = "soft";

/// The items a point may be replaced by: of a kind (any), those that keep.
type Own<'a> = &'a dyn Fn(Option<&str>, &dyn Fn(&Item) -> bool) -> Vec<Line>;

/// One row: an item, its point, and the group that owns it (none for a point the card has no thing for).
struct Line {
    point: i64,
    item: Item,
    group: Option<usize>,
    /// Who acts, for a row with no group: the ready check's word.
    owner: String,
    spin: bool,
    link: Value,
    /// The one row of your call, which starts a fix session.
    begin: bool,
    /// The press the owner cell offers (`{do, words, tip}`: Try the fix again, Try the merge again); null without one.
    again: Value,
    /// What the row's point asks of you when that is its press: the owner cell says it in words for a page that
    /// cannot press (the phone's), and the title leaves it out.
    act: String,
}

pub struct MineFold<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> MineFold<'a> {
    /// The fold of one entry of `myPrs` at `now`, null while it has no ready check.
    pub fn json(pr: &'a Value, now: i64) -> Value {
        let fold = MineFold { pr: Entry(pr), now };
        match truthy(&pr["ready"]) {
            true => fold.draw(),
            false => Value::Null,
        }
    }

    fn key(&self) -> String {
        format!("{}#{}", text(&self.pr["repo"]), self.pr["number"])
    }

    fn draw(&self) -> Value {
        let line = &self.pr["ready"]["line"];
        let groups = Groups::of(self.pr.0, self.now);
        let told = groups.groups();
        let heads: Vec<&str> = list(&self.pr["ready"]["headsUp"])
            .iter()
            .map(text)
            .collect();
        let soft = groups.not_required();
        let state = text(&line["state"]);
        let lines = if state == "ready" {
            Vec::new()
        } else {
            self.lines(&told, &groups)
        };
        let mine = |at: usize| self.row(&lines[at], &told, &groups);
        let rows: Vec<Value> = (0..lines.len()).map(mine).collect();
        let green = if state == "ready" {
            String::new()
        } else {
            self.green(&lines, soft.len())
        };
        json!({
            "line": {"state": state, "left": line["left"], "checks": truthy(&line["checks"])},
            "rows": rows, "green": green, "heads": heads, "told": told.iter().any(|group| group.told),
            "soft": self.soft(&soft, &groups),
        })
    }

    /// The rows of the points, in the points' order: a point the card has the thing itself for is that thing's rows.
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
            if yours && kind == "comments" {
                continue;
            }
            let made = match yours && kind == "calls" {
                true => vec![Self::call_row(point)],
                false => self.points_rows(kind, point, &own),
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

    /// The rows of one point: the items the card has for it, else the point itself. A criterion a finding names is
    /// that finding's row only.
    fn points_rows(&self, kind: &str, point: &Value, own: Own) -> Vec<Line> {
        let criterion = |item: &Item| {
            js_string(&item.criterion) == js_string(&point["ac"]) && !truthy(&item.described)
        };
        let by = match kind == "gap" {
            true => own(Some("finding"), &criterion),
            false => Vec::new(),
        };
        let named = !by.is_empty();
        let found: Vec<Line> = match kind {
            _ if named => by.into_iter().filter(|line| !line.item.call).collect(),
            "findings" => own(Some("finding"), &|item| !item.call),
            "comments" => own(Some("comment"), &|item| !item.call),
            "failing" => own(Some("check"), &|item| !item.soft),
            "conflict" => own(Some("conflict"), &|_| true),
            "calls" => own(None, &|item| item.call),
            "change" => own(Some("change"), &|_| true),
            _ => Vec::new(),
        };
        match named || !found.is_empty() {
            true => found,
            false => vec![Self::ready_row(point)],
        }
    }

    /// A ready point as a row: the card's item shape, no body of its own unless `BODIES` has one.
    fn ready_row(point: &Value) -> Line {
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
        let spin = kind == "running";
        let waiting = WAITING.contains(&kind);
        let act = text(&point["act"]);
        // an act with a press is the owner cell's blue word; its words are not said twice in the title
        let pressed = truthy(&point["again"]);
        let title = match (
            text(&point["owner"]) == "you" && !act.is_empty() && !pressed,
            SAID.contains(&kind),
        ) {
            (true, false) => format!("{words}: {act}"),
            _ => words.to_string(),
        };
        let number = point["point"].as_i64().unwrap_or(0);
        let named = usize::try_from(number - 1)
            .ok()
            .and_then(|at| NAMES.get(at));
        let label = REFS
            .iter()
            .find(|(own, _)| *own == kind)
            .map(|(_, said)| *said);
        let reference = label.or(named.copied()).unwrap_or(kind);
        let id = match truthy(&point["ac"]) {
            true => format!("{kind}-{}", js_string(&point["ac"])),
            false => format!("{kind}-{say}"),
        };
        let mark = if spin {
            "run"
        } else if waiting {
            "wait"
        } else {
            "act"
        };
        let item = Item {
            reference: reference.to_string(),
            call: kind == SESSION_CALL,
            ..Item::new(kind, id, mark, title)
        };
        Line {
            point: number,
            item,
            group: None,
            owner: owner.to_string(),
            spin,
            link: Value::Null,
            begin: false,
            again: point["again"].clone(),
            act: if pressed {
                act.to_string()
            } else {
                String::new()
            },
        }
    }

    /// Your call with comments open: one row says it, yours, and opens to the comments.
    fn call_row(point: &Value) -> Line {
        let say = text(&point["say"]);
        let ends = format!(" · {}", text(&point["owner"]));
        let title = say.strip_suffix(ends.as_str()).unwrap_or(say);
        let number = point["point"].as_i64().unwrap_or(0);
        let named = usize::try_from(number - 1)
            .ok()
            .and_then(|at| NAMES.get(at));
        let item = Item {
            reference: named.map_or("ended", |name| *name).to_string(),
            call: true,
            ..Item::new("ended", "ended".to_string(), "act", title.to_string())
        };
        let link = point["link"].clone();
        Line {
            point: number,
            item,
            group: None,
            owner: "you".to_string(),
            spin: false,
            link,
            begin: true,
            again: Value::Null,
            act: String::new(),
        }
    }

    /// The points with nothing open, named once.
    fn green(&self, lines: &[Line], not_required: usize) -> String {
        let mut open: HashSet<i64> = lines.iter().map(|line| line.point).collect();
        open.extend(
            list(&self.pr["ready"]["missing"])
                .iter()
                .filter_map(|point| point["point"].as_i64()),
        );
        let clear = NAMES.iter().enumerate().filter(|(at, _)| {
            let number = *at as i64 + 1;
            !open.contains(&number) && !(*at == 5 && not_required > 0)
        });
        let names: Vec<&str> = clear.map(|(_, name)| *name).collect();
        if names.is_empty() {
            return String::new();
        }
        let said = names.join(", ");
        let mut chars = said.chars();
        let first = chars
            .next()
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_default();
        format!("{first}{}: clear", chars.as_str())
    }

    /// The failing checks nothing requires, a fold of their own.
    fn soft(&self, soft: &[Item], groups: &Groups) -> Value {
        if soft.is_empty() {
            return Value::Null;
        }
        let passed = self.pr["ci"]["passed"].as_i64().unwrap_or(0);
        let count = soft.len();
        let plural = if count == 1 { "" } else { "s" };
        let rows: Vec<Value> = soft
            .iter()
            .map(|item| {
                let line = Line::of(item.clone(), None);
                self.row(&line, &[], groups)
            })
            .collect();
        json!({"summary": format!("{count} optional check{plural} failed · {passed} passed"), "rows": rows})
    }

    /// A row as the template writes it.
    fn row(&self, line: &Line, groups: &[Group], tool: &Groups) -> Value {
        let item = &line.item;
        let known = |what: &str| item.kind == what;
        let clock = &item.clock;
        let tip = SEVERITY.iter().find(|(name, _)| *name == item.severity);
        let tip = match (known("finding"), tip) {
            (true, Some((_, said))) => said,
            (true, None) => SEVERITY[2].1,
            (false, _) => "",
        };
        json!({
            "id": item.id, "point": line.point, "kind": item.kind, "ref": item.reference, "mark": item.mark, "severity": item.severity,
            "glyph": if line.spin { "spin" } else { "" }, "title": item.title, "who": item.who, "words": item.words,
            "link": line.link, "fresh": item.fresh, "existing": item.existing, "call": item.call, "clock": clock,
            "tip": tip, "body": BODIES.iter().any(|body| *body == item.kind), "open": item.call, "word": "",
            "part": self.part(item), "owner": self.owner(line, groups, tool),
        })
    }

    /// What the page keeps a row by. A call is a row of one id, so it names the comments it holds: the next call is
    /// another part and starts as it starts, not as the last one was left.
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

    /// Ask › on a row: a finding's title and place over its problem, a comment's author and words, else its title.
    fn ask(&self, item: &Item) -> Value {
        let (head, words) = match item.kind.as_str() {
            "finding" => (
                format!("{} · {}", item.title, item.place),
                item.problem.clone(),
            ),
            "comment" => (item.who.clone(), item.words.clone()),
            _ => (item.title.clone(), String::new()),
        };
        json!({"id": format!("{} {}", self.key(), item.id), "head": head, "words": words})
    }

    /// The right column: a session's name is its menu, You has its move for a tooltip; Ask › before either.
    fn owner(&self, line: &Line, groups: &[Group], tool: &Groups) -> Value {
        let item = &line.item;
        if item.soft {
            return json!({"kind": "soft"});
        }
        let group = line.group.map(|at| &groups[at]);
        let tell = &self.pr["thread"]["tell"];
        let name = group.map_or(line.owner.as_str(), |group| group.who.as_str());
        let live = group.map_or("", |group| group.live.as_str());
        let you = group.map_or(line.owner == "you", |group| group.key == "you");
        let said = match live.is_empty() {
            true => name.to_string(),
            false => format!("{name} · {live}"),
        };
        let named = truthy(tell) && truthy(&tell["name"]);
        let repo = text(&self.pr["repo"]);
        let told = match group {
            Some(group) => group.told,
            None => named && line.owner == short(text(&tell["name"]), repo),
        };
        let ask = self.ask(item);
        if told && truthy(tell) {
            let facts = groups
                .iter()
                .find(|group| group.told)
                .map(|group| group.facts.clone());
            let clock = text(&item.clock["text"]);
            let lives = list(&self.pr["live"]).iter().map(|one| text(&one["text"]));
            let parts = std::iter::once(hover(tell))
                .chain(facts.unwrap_or_default())
                .chain(std::iter::once(clock.to_string()))
                .chain(lives.map(str::to_string));
            let title: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
            let id = text(&tell["session"]);
            return json!({"kind": "told", "name": name, "id": id, "live": live, "said": said, "title": title.join(" · "), "ask": ask});
        }
        if line.begin {
            let holds = text(&tell["holds"]);
            return json!({"kind": "call", "name": name, "said": said, "ask": ask, "start": tool.no_session(), "holds": holds, "again": null, "act": ""});
        }
        if truthy(&line.again) {
            return json!({"kind": "call", "name": name, "said": said, "ask": ask, "start": false, "holds": "", "again": line.again, "act": line.act});
        }
        if you {
            return json!({"kind": "you", "name": "You", "said": said, "ask": ask});
        }
        match group {
            Some(group) if group.key.starts_with("s:") => {
                json!({"kind": "session", "name": name, "id": group.id, "live": live, "said": said})
            }
            _ => json!({"kind": "plain", "name": name, "said": said}),
        }
    }
}

impl Line {
    /// An item the card has, its group's index when it is in one.
    fn of(item: Item, group: Option<usize>) -> Line {
        Line {
            point: 0,
            item,
            group,
            owner: String::new(),
            spin: false,
            link: Value::Null,
            begin: false,
            again: Value::Null,
            act: String::new(),
        }
    }
}

/// The fold with what you left kept on it: the whole fold and the optional checks' fold by their part, each row by its
/// id. A part never kept is as it starts: the fold open, the optional checks folded, a row open when it waits for your
/// call. `kept` gives a kept value by its key, "orders#12 ready".
pub fn kept(fold: &Value, key: &str, kept: &dyn Fn(&str) -> Option<Value>) -> Value {
    let mut fold = fold.clone();
    if fold.is_null() {
        return fold;
    }
    let held = |part: &str, start: bool| {
        kept(&format!("{key} {part}")).map_or(start, |said| truthy(&said))
    };
    fold["open"] = json!(held(READY, true));
    let rows = |rows: &mut Value| {
        for row in rows.as_array_mut().into_iter().flatten() {
            let (start, part) = (truthy(&row["call"]), text(&row["part"]).to_string());
            row["open"] = json!(held(&part, start));
        }
    };
    rows(&mut fold["rows"]);
    if truthy(&fold["soft"]) {
        fold["soft"]["open"] = json!(held(SOFT, false));
        rows(&mut fold["soft"]["rows"]);
    }
    fold
}
