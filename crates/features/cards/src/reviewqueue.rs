use std::collections::HashMap;

use prw_answers::background::ReviewSide;
use prw_answers::cardrun::{RunLock, RunProgress};
use prw_answers::queue::{
    Moves, QueueAnswer, QueueBar, QueueList, QueueMark, QueueOpens, QueueRow, QueueTone,
    QueueWorkers, Step,
};
use prw_answers::reviewnote::{BackgroundNote, QueuedNote};
use prw_types::{clock, PrNumber};
use serde_json::Value;

use crate::mineentry::{list, span, text, truthy};
use crate::minequeue::{hours_on, hours_start, reviews_start_for_auto, TypedQueue, Workers};
use crate::minestate::MineState;
use crate::pageheader::PageHeader;
use crate::queueorder::{Orderable, QueueOrder};
use crate::ready::plural;
use crate::reviewgo::ReviewGo;
use crate::reviewrun::ReviewRun;
use crate::teammate::{RepoState, TeammateCard};

const NEXT_REVIEW: &str = "review again";

pub(crate) struct Short {
    key: &'static str,
    running: &'static str,
    queued: &'static str,
    job: &'static str,
}

const SHORT: [Short; 2] = [
    Short {
        key: "conflict",
        running: "Suggesting how to resolve its conflicts",
        queued: "conflict with main: suggestions",
        job: "conflict suggestions",
    },
    Short {
        key: "checks",
        running: "Investigating its failing checks",
        queued: "failing checks: an investigation",
        job: "failing checks investigation",
    },
];

impl Short {
    pub(crate) fn of(note: &Value) -> Option<&'static Short> {
        SHORT.iter().find(|short| truthy(&note[short.key]))
    }

    pub(crate) fn of_queued(queued: &QueuedNote) -> Option<&'static Short> {
        if queued.short.conflict {
            Some(&SHORT[0])
        } else if queued.short.checks {
            Some(&SHORT[1])
        } else {
            None
        }
    }

    pub(crate) fn of_background(background: &BackgroundNote) -> Option<&'static Short> {
        if background.short.conflict {
            Some(&SHORT[0])
        } else if background.short.checks {
            Some(&SHORT[1])
        } else {
            None
        }
    }
}

struct Which {
    side: ReviewSide,
    name: &'static str,
    title: &'static str,
    whose: &'static str,
    mine: bool,
}

const QUEUES: [Which; 2] = [
    Which {
        side: ReviewSide::Prs,
        name: "prs",
        title: "PR reviews",
        whose: "reviews of other people's PRs",
        mine: false,
    },
    Which {
        side: ReviewSide::Mine,
        name: "mine",
        title: "My PRs",
        whose: "private reviews of your PRs",
        mine: true,
    },
];

#[derive(Clone)]
struct QueuePr {
    repo: String,
    number: PrNumber,
    title: String,
    lines: Option<u64>,
    mine: bool,
    reason: String,
    auto_review_on: bool,
    queued: Option<QueuedNote>,
    background: Option<BackgroundNote>,
    lock: Option<RunLock>,
    progress: Option<RunProgress>,
}

impl QueuePr {
    fn from_teammate(pr: &TeammateCard) -> Self {
        Self {
            repo: pr.repo.clone(),
            number: pr.number,
            title: pr.title.clone(),
            lines: Some(u64::from(pr.lines)),
            mine: false,
            reason: pr.reason.clone(),
            auto_review_on: pr.auto_review.as_ref().is_some_and(|auto| auto.on),
            queued: pr.note.queued.clone(),
            background: pr.note.background.clone(),
            lock: pr.run.lock.clone(),
            progress: pr.run.progress.clone(),
        }
    }

    fn from_mine_json(pr: &Value) -> Self {
        let queued = (!pr["queued"].is_null())
            .then(|| serde_json::from_value::<QueuedNote>(pr["queued"].clone()).ok())
            .flatten();
        let background = (!pr["background"].is_null())
            .then(|| serde_json::from_value::<BackgroundNote>(pr["background"].clone()).ok())
            .flatten();
        let lock = (!pr["lock"].is_null()).then(|| RunLock {
            step: usize::try_from(pr["lock"]["step"].as_u64().unwrap_or(0)).unwrap_or(0),
            of: usize::try_from(pr["lock"]["of"].as_u64().unwrap_or(0)).unwrap_or(0),
            ..RunLock::default()
        });
        let progress = (!pr["background"]["progress"].is_null()).then(|| RunProgress {
            step: usize::try_from(pr["background"]["progress"]["step"].as_u64().unwrap_or(0))
                .unwrap_or(0),
            of: usize::try_from(pr["background"]["progress"]["of"].as_u64().unwrap_or(0))
                .unwrap_or(0),
            ..RunProgress::default()
        });
        Self {
            repo: text(&pr["repo"]).to_string(),
            number: PrNumber::new(pr["number"].as_u64().unwrap_or(0)),
            title: text(&pr["title"]).to_string(),
            lines: pr["lines"].as_u64(),
            mine: true,
            reason: text(&pr["reason"]).to_string(),
            auto_review_on: truthy(&pr["autoReview"]["on"]),
            queued,
            background,
            lock,
            progress,
        }
    }

    fn stub(repo: &str, number: PrNumber, mine: bool) -> Self {
        Self {
            repo: repo.to_string(),
            number,
            title: String::new(),
            lines: None,
            mine,
            reason: String::new(),
            auto_review_on: false,
            queued: None,
            background: Some(BackgroundNote {
                phase: "reviewing".into(),
                ..BackgroundNote::default()
            }),
            lock: None,
            progress: None,
        }
    }

    fn key(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }

    fn runs(&self) -> bool {
        self.background
            .as_ref()
            .is_some_and(BackgroundNote::reviewing)
    }

    fn is_mine(&self) -> bool {
        self.mine
            || self
                .queued
                .as_ref()
                .is_some_and(|queued| queued.wait.private)
    }
}

impl Orderable for QueuePr {
    fn queued_note(&self) -> Option<&QueuedNote> {
        self.queued.as_ref()
    }

    fn line_count(&self) -> i64 {
        self.lines.and_then(|n| i64::try_from(n).ok()).unwrap_or(0)
    }
}

struct Line {
    pr: QueuePr,
    running: bool,
    mine: bool,
    stub: bool,
    next: Vec<String>,
    place: String,
}

impl Line {
    fn new(pr: QueuePr, mine: bool, running: bool, stub: bool) -> Self {
        let mine = mine || pr.queued.as_ref().is_some_and(|queued| queued.wait.private);
        Line {
            pr,
            running,
            mine,
            stub,
            next: Vec::new(),
            place: String::new(),
        }
    }

    fn key(&self) -> String {
        self.pr.key()
    }

    fn held(&self) -> bool {
        self.pr
            .background
            .as_ref()
            .and_then(|background| background.paused.as_deref())
            .is_some_and(|at| !at.is_empty())
    }

    fn movable(&self) -> bool {
        !self.running && !self.stub && self.short().is_none()
    }

    fn short(&self) -> Option<&'static Short> {
        if self.running {
            self.pr.background.as_ref().and_then(Short::of_background)
        } else {
            self.pr.queued.as_ref().and_then(Short::of_queued)
        }
    }
}

struct Side {
    keys: Vec<String>,
    at: HashMap<String, usize>,
}

impl Side {
    fn of(lines: &[Line], mine: bool) -> Side {
        let mut side = Side {
            keys: Vec::new(),
            at: HashMap::new(),
        };
        for line in lines
            .iter()
            .filter(|line| line.movable() && line.mine == mine)
        {
            let key = line.key();
            if !side.at.contains_key(&key) {
                side.at.insert(key.clone(), side.keys.len());
                side.keys.push(key);
            }
        }
        side
    }

    fn up(&self, key: &str) -> bool {
        self.at.get(key).is_some_and(|at| *at > 0)
    }

    fn down(&self, key: &str) -> bool {
        self.at.get(key).is_some_and(|at| at + 1 < self.keys.len())
    }

    fn swapped(&self, key: &str, down: bool) -> Option<Vec<String>> {
        let at = *self.at.get(key)?;
        let to = if down { at + 1 } else { at.checked_sub(1)? };
        if to >= self.keys.len() {
            return None;
        }
        let mut moved = self.keys.clone();
        moved.swap(at, to);
        Some(moved)
    }
}

pub struct Moved {
    pub order: Vec<String>,
    pub first: Option<String>,
}

struct Order {
    theirs: Side,
    mine: Side,
}

impl Order {
    fn of(lines: &[Line]) -> Order {
        Order {
            theirs: Side::of(lines, false),
            mine: Side::of(lines, true),
        }
    }

    fn moved(&self, key: &str, down: bool) -> Option<Moved> {
        let (mine, own) = if self.theirs.at.contains_key(key) {
            (false, &self.theirs)
        } else {
            (true, &self.mine)
        };
        let moved = own.swapped(key, down)?;
        let first = (moved[0] == key).then(|| key.to_string());
        let order = if mine {
            self.theirs.keys.iter().chain(&moved).cloned().collect()
        } else {
            moved.iter().chain(&self.mine.keys).cloned().collect()
        };
        Some(Moved { order, first })
    }

    fn moves(&self, line: &Line) -> Option<Moves> {
        if !line.movable() {
            return None;
        }
        let own = if line.mine { &self.mine } else { &self.theirs };
        let key = line.key();
        Some(Moves {
            up: own.up(&key),
            down: own.down(&key),
        })
    }
}

pub struct ReviewQueue<'a> {
    header: &'a PageHeader,
    repos: &'a [RepoState],
    cards: &'a Value,
    now: i64,
    plus: bool,
}

impl ReviewQueue<'_> {
    pub fn moved(
        header: &PageHeader,
        repos: &[RepoState],
        cards: &Value,
        now: i64,
        plus: bool,
        key: &str,
        dir: &str,
    ) -> Option<Moved> {
        let down = match dir {
            "up" => false,
            "down" => true,
            _ => return None,
        };
        let queue = ReviewQueue {
            header,
            repos,
            cards,
            now,
            plus,
        };
        let prs = queue.prs();
        Order::of(&queue.lines(&prs)).moved(key, down)
    }

    pub fn window_for(
        header: &PageHeader,
        repos: &[RepoState],
        cards: &Value,
        now: i64,
        plus: bool,
    ) -> QueueAnswer {
        let queue = ReviewQueue {
            header,
            repos,
            cards,
            now,
            plus,
        };
        let prs = queue.prs();
        let lines = queue.lines(&prs);
        let order = Order::of(&lines);
        let queues: Vec<QueueList> = QUEUES
            .iter()
            .filter(|which| plus || !which.mine)
            .map(|which| queue.list(which, &lines, &order))
            .collect();
        let placed = prs
            .iter()
            .any(|pr| pr.queued.as_ref().is_some_and(|q| q.flags.placed));
        QueueAnswer {
            queues,
            notes: queue.notes(&lines),
            placed,
        }
    }

    fn prs(&self) -> Vec<QueuePr> {
        let others = self
            .repos
            .iter()
            .flat_map(|repo| &repo.prs)
            .map(QueuePr::from_teammate);
        if !self.plus {
            return others.collect();
        }
        let mine = list(&self.cards["myPrs"])
            .iter()
            .map(QueuePr::from_mine_json);
        others.chain(mine).collect()
    }

    fn lines(&self, prs: &[QueuePr]) -> Vec<Line> {
        let waiting = Self::waiting(prs);
        let mut top = [0_i64; 2];
        for line in &waiting {
            let at = usize::from(line.mine);
            top[at] = top[at].max(Self::server_place(line));
        }
        let queued: Vec<&QueuePr> = prs.iter().filter(|pr| pr.queued.is_some()).collect();
        let ordered = QueueOrder::placed(&queued);
        let mut lines = Self::fold(self.running(prs).into_iter().chain(waiting));
        for line in lines.iter_mut().filter(|line| !line.running) {
            let at = usize::from(line.mine);
            line.place = match Self::server_place(line) {
                0 if ordered => "–".to_string(),
                0 => {
                    top[at] += 1;
                    top[at].to_string()
                }
                place => place.to_string(),
            };
        }
        lines
    }

    fn server_place(line: &Line) -> i64 {
        line.pr.queued.as_ref().and_then(|q| q.place).unwrap_or(0)
    }

    fn running(&self, prs: &[QueuePr]) -> Vec<Line> {
        let named = self.header.background.running.iter().cloned();
        let mut keys: Vec<String> = Vec::new();
        for key in named.chain(prs.iter().filter(|pr| pr.runs()).map(QueuePr::key)) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        let mut lines: Vec<Line> = keys.iter().map(|key| self.pass(key, prs)).collect();
        let began = |line: &Line| {
            line.pr
                .background
                .as_ref()
                .and_then(|b| clock::parse(&b.started_at))
                .unwrap_or(i64::MAX)
        };
        lines.sort_by_key(|line| (line.held(), began(line)));
        lines
    }

    fn pass(&self, key: &str, prs: &[QueuePr]) -> Line {
        if let Some(pr) = prs.iter().find(|pr| pr.key() == key && pr.runs()) {
            return Line::new(pr.clone(), pr.mine, true, false);
        }
        if let Some(pr) = prs.iter().find(|pr| pr.key() == key) {
            let mut pr = pr.clone();
            pr.background = Some(BackgroundNote {
                phase: "reviewing".into(),
                ..BackgroundNote::default()
            });
            return Line::new(pr.clone(), pr.mine, true, false);
        }
        let (repo, number) = key.split_once('#').unwrap_or((key, ""));
        let yours = self
            .header
            .background
            .runs
            .mine
            .iter()
            .any(|one| one == key);
        let stub = QueuePr::stub(
            repo,
            PrNumber::new(number.parse::<u64>().unwrap_or(0)),
            yours,
        );
        Line::new(stub, yours, true, true)
    }

    fn waiting(prs: &[QueuePr]) -> Vec<Line> {
        let mut lines = Vec::new();
        for mine in [false, true] {
            let group: Vec<&QueuePr> = prs
                .iter()
                .filter(|pr| pr.queued.is_some() && pr.is_mine() == mine)
                .collect();
            let ordered = QueueOrder::of(&group);
            lines.extend(
                ordered
                    .into_iter()
                    .map(|pr| Line::new(pr.clone(), mine, false, false)),
            );
        }
        lines
    }

    fn fold(lines: impl Iterator<Item = Line>) -> Vec<Line> {
        let mut kept: Vec<Line> = Vec::new();
        for line in lines {
            let key = line.key();
            match kept.iter_mut().find(|host| host.key() == key) {
                Some(host) => {
                    let job = line.short().map_or(NEXT_REVIEW, |short| short.job);
                    host.next.push(format!("Next: {job}, after this pass"));
                }
                None => kept.push(line),
            }
        }
        kept
    }

    fn list(&self, which: &Which, lines: &[Line], order: &Order) -> QueueList {
        let own: Vec<&Line> = lines
            .iter()
            .filter(|line| line.mine == which.mine)
            .collect();
        let rows: Vec<QueueRow> = own.iter().map(|line| self.row(line, order)).collect();
        let workers = Workers::of(self.header, which.side);
        let (most, busy) = (workers.most(), workers.busy());
        let count = |wanted: QueueMark| rows.iter().filter(|row| row.mark == wanted).count();
        let (state, tone) = match (count(QueueMark::Running), count(QueueMark::Place)) {
            (0, 0) => ("idle".to_string(), QueueTone::Muted),
            (0, queued) => (format!("{queued} queued"), QueueTone::Muted),
            (running, _) => (format!("{running} running"), QueueTone::Blue),
        };
        let n = u32::try_from(most.max(0)).unwrap_or(u32::MAX);
        let number = plural(n, "worker");
        let tip = format!(
            "{number}: {busy} busy, {} free. Each worker is one session on the {}, side by side; each one uses usage at the same time",
            (most - busy).max(0),
            which.whose
        );
        let top = if self.header.background.at_once_most > 0 {
            i64::from(self.header.background.at_once_most)
        } else {
            most
        };
        let step = |on: bool, tip: String| Step { on, tip };
        let word = if most == 1 { "worker" } else { "workers" };
        QueueList {
            name: which.name.into(),
            title: which.title.into(),
            workers: QueueWorkers {
                words: format!("{word} · {busy} busy"),
                tip,
                n,
                less: if most > 1 {
                    step(true, "One worker less".into())
                } else {
                    step(false, "1 at least".into())
                },
                more: if most < top {
                    step(
                        true,
                        "One more worker: more usage at the same time, asks first".into(),
                    )
                } else {
                    step(false, format!("{top} at most"))
                },
            },
            empty: rows.is_empty().then(|| "Nothing queued".into()),
            bar: QueueBar {
                words: format!("{}: {state}, {number}", which.title),
                tone,
            },
            rows,
        }
    }

    fn row(&self, line: &Line, order: &Order) -> QueueRow {
        let pr = &line.pr;
        let mark = match (line.running, line.held()) {
            (true, true) => QueueMark::Paused,
            (true, false) => QueueMark::Running,
            (false, _) => QueueMark::Place,
        };
        let what = format!("{} #{}", pr.repo, pr.number);
        let what = match pr.lines {
            Some(lines) => format!(
                "{what} · {}",
                plural(u32::try_from(lines).unwrap_or(u32::MAX), "line")
            ),
            None => what,
        };
        let tone = if line.running && line.held() {
            QueueTone::Amber
        } else {
            QueueTone::Muted
        };
        let presses = match (line.running, line.stub) {
            (true, false) => {
                ReviewRun::presses_for(&pr.repo, pr.number, pr.background.as_ref(), line.mine)
            }
            _ => Vec::new(),
        };
        let opens = match (line.stub, line.mine) {
            (true, _) => None,
            (false, true) => Some(QueueOpens::Mine),
            (false, false) => Some(QueueOpens::Reviews),
        };
        let held = if line.running || line.stub {
            None
        } else {
            ReviewGo::held_for(&pr.repo, pr.number, pr.queued.as_ref())
        };
        QueueRow {
            key: line.key(),
            repo: pr.repo.clone(),
            number: pr.number,
            title: pr.title.clone(),
            mine: line.mine,
            stub: line.stub,
            mark,
            place: line.place.clone(),
            what,
            why: self.why(line),
            tone,
            next: line.next.clone(),
            held,
            presses,
            opens,
            moves: order.moves(line),
        }
    }

    fn why(&self, line: &Line) -> String {
        let mut parts = if line.running {
            self.running_why(line)
        } else {
            self.queued_why(line)
        };
        if line.mine {
            parts.push("private".to_string());
        }
        parts.join(" · ")
    }

    fn running_why(&self, line: &Line) -> Vec<String> {
        let pr = &line.pr;
        let background = pr.background.as_ref();
        if let Some(bg) = background.filter(|_| line.held()) {
            return vec![MineState::held_why_typed(bg, self.now)];
        }
        let kind = line.short().map_or("Reviewing now", |short| short.running);
        let mut parts = vec![kind.to_string()];
        let (step, of) = if let Some(lock) = pr.lock.as_ref() {
            (
                (lock.step > 0).then_some(lock.step),
                (lock.of > 0).then_some(lock.of),
            )
        } else if let Some(progress) = pr.progress.as_ref() {
            (
                (progress.step > 0).then_some(progress.step),
                (progress.of > 0).then_some(progress.of),
            )
        } else {
            (None, None)
        };
        let has_begun = background
            .and_then(|bg| bg.begun_at.as_deref())
            .is_some_and(|at| !at.is_empty());
        match (step, of) {
            (Some(step), Some(of)) => parts.push(format!("step {step} of {of}")),
            (Some(step), None) => parts.push(format!("step {step}")),
            (None, _) if !has_begun => parts.push("starting".to_string()),
            (None, _) => {}
        }
        let since = background
            .and_then(|bg| clock::parse(&bg.started_at))
            .map_or_else(String::new, |at| clock::when(at, self.now));
        if !since.is_empty() {
            parts.push(format!("since {since}"));
        }
        parts
    }

    fn queued_why(&self, line: &Line) -> Vec<String> {
        let pr = &line.pr;
        let Some(queued) = pr.queued.as_ref() else {
            return Vec::new();
        };
        let mut parts = Vec::new();
        if let Some(short) = line.short() {
            parts.push(short.queued.to_string());
        }
        let limit = TypedQueue::of(Some(queued), pr.runs(), self.now).filter(TypedQueue::limited);
        if let Some(limit) = limit {
            parts.push(limit.limit());
        } else if let Some(until) = queued.quiet_until.as_deref().filter(|at| !at.is_empty()) {
            let until =
                clock::parse(until).map_or_else(String::new, |at| clock::when(at, self.now));
            parts.push(if queued.wait.pushes.unwrap_or(false) {
                format!("waits until you stop pushing, until {until}")
            } else {
                format!("waits for its author until {until}")
            });
        } else if queued.place.unwrap_or(0) == 0
            && !queued.flags.asked
            && (queued.why == "hours" || !hours_on(self.header))
        {
            parts.push(format!("starts at {}", hours_start(self.header)));
        }
        let held = TypedQueue::of(Some(queued), pr.runs(), self.now)
            .filter(|_| queued.blocked_by.is_some());
        let holds = held.is_some();
        parts.extend(held.map(|held| held.blocked()));
        if !queued.flags.placed && queued.flags.asked && !holds {
            parts.push("Review now".to_string());
        }
        if queued.wait.retried {
            parts.push("once more (stopped at its time limit)".to_string());
        }
        if let Some(since) = queued
            .waiting_since
            .as_deref()
            .filter(|since| !since.is_empty())
        {
            let waited = span(since, self.now);
            parts.push(format!("waited {waited}, goes first"));
        }
        if parts.is_empty() {
            let reason = if !pr.reason.is_empty() && !line.mine {
                pr.reason.as_str()
            } else {
                "new push"
            };
            parts.push(reason.to_string());
        }
        parts
    }

    fn notes(&self, lines: &[Line]) -> Vec<String> {
        let (background, watcher) = (&self.header.background, &self.header.watcher);
        let why = background
            .why
            .as_deref()
            .filter(|why| !why.is_empty())
            .unwrap_or("automatic review is off");
        let note = if watcher.off_since.is_some() {
            "The watcher is off: nothing starts until Power on".to_string()
        } else if !lines
            .iter()
            .any(|line| reviews_start_for_auto(line.pr.auto_review_on, self.header))
        {
            format!("Nothing starts by itself: {why}")
        } else if watcher.manual {
            "Manual: Check now starts the next one".to_string()
        } else {
            String::new()
        };
        let limit = &self.header.auto_review;
        let today = match limit.max_per_day {
            Some(max) if max > 0 => format!("{} of {max} passes today", limit.today),
            _ => String::new(),
        };
        let mut notes = Vec::new();
        if !lines.is_empty() && !note.is_empty() {
            notes.push(note);
        }
        if !today.is_empty() {
            notes.push(today);
        }
        notes
    }
}

#[cfg(test)]
#[path = "tests/reviewqueue.rs"]
mod tests;
