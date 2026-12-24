use std::collections::HashSet;

use prw_answers::mineparts::{CardFold, FoldLine, FoldOwner, FoldPress, FoldRow, SoftFold};
use prw_answers::myprs::RowMark;
use prw_types::capital::capital;

use crate::mineentry::{short, Entry};
use crate::mineitems::{Item, MineItems};
use crate::mineopens::row_body;
use crate::mineowners::{Group, Groups};
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::ready::{ReadyAgain, ReadyKind, ReadyLineState, ReadyOwner, ReadyPoint};

const NAMES: [&str; 7] = [
    "Review",
    "comments",
    "criteria",
    "waits",
    "questions",
    "checks",
    "your call",
];
const WAITING: [ReadyKind; 8] = [
    ReadyKind::Wait,
    ReadyKind::After,
    ReadyKind::Base,
    ReadyKind::Readers,
    ReadyKind::Fixed,
    ReadyKind::Reviewing,
    ReadyKind::Approval,
    ReadyKind::TeammateReviewing,
];
const SAID: [ReadyKind; 2] = [ReadyKind::Go, ReadyKind::AfterClosed];
pub(crate) const SESSION_CALL: &str = "sessioncall";

type Own<'a> = &'a dyn Fn(Option<&str>, &dyn Fn(&Item) -> bool) -> Vec<Line>;

struct Line {
    point: u32,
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
    pub fn of(pr: &'a OwnCard, header: &'a PageHeader, now: i64) -> Option<CardFold> {
        let fold = MineFold {
            pr: Entry(pr),
            header: Some(header),
            now,
        };
        pr.ready.is_some().then(|| fold.draw())
    }

    pub(crate) fn review_rows(pr: &'a OwnCard, now: i64) -> Vec<FoldRow> {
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
        let Some(ready) = &self.pr.ready else {
            return CardFold::default();
        };
        let line = &ready.line;
        let groups = Groups::of(self.pr.0, self.now);
        let told = groups.groups();
        let heads = ready.heads_up.clone();
        let soft = groups.not_required();
        let is_ready = line.state == ReadyLineState::Ready;
        let lines = if is_ready {
            Vec::new()
        } else {
            self.lines(&told, &groups)
        };
        let mine = |at: usize| self.row(&lines[at], &told, &groups, true);
        let rows: Vec<FoldRow> = (0..lines.len()).map(mine).collect();
        let green = if is_ready {
            String::new()
        } else {
            self.green(&lines, soft.len())
        };
        CardFold {
            line: FoldLine {
                state: line.state.as_str().to_string(),
                left: Some(line.left),
                checks: line.checks,
                say: line.say.clone().unwrap_or_default(),
                asked: line.asked.clone().unwrap_or_default(),
            },
            rows,
            green,
            heads,
            soft: self.soft(&soft, &groups),
        }
    }

    fn lines(&self, groups: &[Group], tool: &Groups) -> Vec<Line> {
        let Some(ready) = &self.pr.ready else {
            return Vec::new();
        };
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
        for point in &ready.line.items {
            let made = if yours && point.kind == ReadyKind::Calls {
                vec![Self::call_row(point)]
            } else {
                self.points_rows(point, &own)
            };
            for mut line in made {
                line.point = point.point;
                if seen.insert(format!("{}:{}", line.item.kind, line.item.id)) {
                    lines.push(line);
                }
            }
        }
        lines
    }

    fn points_rows(&self, point: &ReadyPoint, own: Own) -> Vec<Line> {
        let point_ac = point.ac.as_deref().unwrap_or("");
        let criterion = |item: &Item| {
            item.criterion.as_deref().unwrap_or("") == point_ac
                && item.described.as_deref().is_none_or(str::is_empty)
        };
        let by = if point.kind == ReadyKind::Gap {
            own(Some("finding"), &criterion)
        } else {
            Vec::new()
        };
        let named = !by.is_empty();
        let found: Vec<Line> = if named {
            by.into_iter().filter(|line| !line.item.call).collect()
        } else {
            match point.kind {
                ReadyKind::Findings => own(Some("finding"), &|item| !item.call && !item.existing),
                ReadyKind::Comments => own(Some("comment"), &|item| !item.call),
                ReadyKind::Failing => own(Some("check"), &|item| !item.soft),
                ReadyKind::Conflict => own(Some("conflict"), &|_| true),
                ReadyKind::Calls => own(None, &|item| item.call),
                ReadyKind::Change => own(Some("change"), &|_| true),
                ReadyKind::Reviewing
                | ReadyKind::Unreviewed
                | ReadyKind::Local
                | ReadyKind::Readers
                | ReadyKind::Draft
                | ReadyKind::Go
                | ReadyKind::Wait
                | ReadyKind::AfterClosed
                | ReadyKind::After
                | ReadyKind::Base
                | ReadyKind::Questions
                | ReadyKind::Running
                | ReadyKind::Behind
                | ReadyKind::Merge
                | ReadyKind::SessionCall
                | ReadyKind::Approval
                | ReadyKind::TeammateReviewing
                | ReadyKind::TeammateStopped
                | ReadyKind::Gap
                | ReadyKind::Fixed
                | ReadyKind::Push
                | ReadyKind::Finding => Vec::new(),
            }
        };
        match named || !found.is_empty() {
            true => found,
            false if point.kind == ReadyKind::Calls => vec![Self::call_row(point)],
            false => vec![self.ready_row(point)],
        }
    }

    fn ready_row(&self, point: &ReadyPoint) -> Line {
        let kind = point.kind;
        let kind_str = kind.as_str();
        let fixed = kind == ReadyKind::Fixed;
        let owner = if fixed {
            "the review"
        } else {
            point.owner.as_str()
        };
        let say = point.say.as_str();
        let ends = format!(" · {}", point.owner.as_str());
        let bare = say.strip_suffix(ends.as_str()).unwrap_or(say);
        let words = match (fixed, point.short.as_deref().unwrap_or("")) {
            (true, _) => say.split(" · ").next().unwrap_or(say),
            (false, "") => bare,
            (false, short) => short,
        };
        let waiting = WAITING.contains(&kind);
        let act = point.act.as_deref().unwrap_or("");
        let again = press_of(&point.again);
        let pressed = again.is_some();
        let claimed = self.pr.ticket_claim.is_some();
        let title = match (
            !claimed && point.owner == ReadyOwner::You && !act.is_empty() && !pressed,
            SAID.contains(&kind),
        ) {
            (true, false) => format!("{words}: {act}"),
            _ => words.to_string(),
        };
        let id = match point.ac.as_deref().filter(|ac| !ac.is_empty()) {
            Some(ac) => format!("{kind_str}-{ac}"),
            None => format!("{kind_str}-{say}"),
        };
        let mark = if kind == ReadyKind::Running {
            RowMark::Run
        } else if waiting {
            RowMark::Wait
        } else {
            RowMark::Act
        };
        let item = Item {
            call: kind == ReadyKind::SessionCall || (kind == ReadyKind::Go && owner == "you"),
            ..Item::new(kind_str, id, mark, title)
        };
        Line {
            point: point.point,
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

    fn call_row(point: &ReadyPoint) -> Line {
        let say = point.say.as_str();
        let ends = format!(" · {}", point.owner.as_str());
        let bare = say.strip_suffix(ends.as_str()).unwrap_or(say);
        let item = Item {
            call: true,
            ..Item::new("ended", "ended".to_string(), RowMark::Act, bare.to_string())
        };
        Line {
            point: point.point,
            item,
            group: None,
            owner: "you".to_string(),
            begin: true,
            again: None,
            act: String::new(),
        }
    }

    fn green(&self, lines: &[Line], not_required: usize) -> String {
        let mut open: HashSet<u32> = lines.iter().map(|line| line.point).collect();
        if let Some(ready) = &self.pr.ready {
            open.extend(ready.missing.iter().map(|point| point.point));
        }
        let has_findings = !MineItems::of(self.pr.0).found().is_empty();
        let clear = NAMES.iter().enumerate().filter(|(at, _)| {
            let number = u32::try_from(*at).unwrap_or(u32::MAX) + 1;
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
        let passed = self.pr.ci.passed;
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
                part.push_str(&thread.id);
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
        if let Some(claim) = &self.pr.ticket_claim {
            return FoldOwner {
                kind: "plain".into(),
                name: claim.name.clone(),
                said: claim.name.clone(),
                ..FoldOwner::default()
            };
        }
        let group = line.group.map(|at| &groups[at]);
        let tell = self.pr.thread.as_ref().and_then(|t| t.tell.as_ref());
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
        let tell_name = tell
            .and_then(|t| t.name.as_deref())
            .filter(|name| !name.is_empty());
        let repo = self.pr.repo.as_str();
        let told = match group {
            Some(group) => group.told,
            None => tell_name.is_some_and(|n| line.owner == short(n, repo)),
        };
        if told && tell.is_some() {
            return FoldOwner {
                kind: "told".into(),
                name: name.to_string(),
                said,
                title: self.told_title(item, groups),
                ..FoldOwner::default()
            };
        }
        if line.begin {
            let holds = tell
                .and_then(|t| t.holds.as_deref())
                .unwrap_or("")
                .to_string();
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

    fn told_title(&self, item: &Item, groups: &[Group]) -> String {
        let facts = groups
            .iter()
            .find(|group| group.told)
            .map(|group| group.facts.clone());
        let lives = self.pr.sessions.live.iter().map(|one| one.text.as_str());
        let parts = facts
            .unwrap_or_default()
            .into_iter()
            .chain(std::iter::once(item.clock.clone()))
            .chain(lives.map(str::to_string));
        let title: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
        title.join(" · ")
    }
}

fn press_of(again: &ReadyAgain) -> Option<FoldPress> {
    match again {
        ReadyAgain::Press(press) => Some(FoldPress {
            word: press.word.to_string(),
            words: press.words.to_string(),
            tip: press.tip.to_string(),
            ask: None,
        }),
        ReadyAgain::None | ReadyAgain::Null => None,
    }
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
