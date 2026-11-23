//! The Review queue for the native window: the two queues (PR reviews, My PRs), each with the reviews that run, then the PRs
//! that wait for one, and for each row its mark, what it is, why it waits and the presses it offers; the words of each
//! queue's workers and of the status bar's two items; and the notes under the list. The page works the same out in
//! `lineEntries`, `lineNote` and `lineToday` of `dashboard/index.html` and in `dashboard/ui/queuerow/` and `queuefold/`; the
//! window only draws what is here.
use std::borrow::Cow;

use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, said, span, text, truthy};
use crate::minequeue::{hours_on, hours_start, Queue, Workers};
use crate::minestate::MineState;
use crate::queueorder::QueueOrder;
use crate::ready::plural;
use crate::reviewgo::ReviewGo;
use crate::reviewrun::ReviewRun;

/// What a row says of a later job of its PR: a PR stands once, and its later jobs are lines under its row.
const NEXT_REVIEW: &str = "review again";

/// A short pass is no review: its kind's key on a card's note, the words while it runs, the words while it waits and the
/// name of a later job of that kind.
struct Short {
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

/// One of the two queues: the name its workers have in the status, its title, whose reviews it holds in the words of its
/// workers' hover text, and whether it is the queue of your own PRs.
struct Which {
    name: &'static str,
    title: &'static str,
    whose: &'static str,
    mine: bool,
}

/// The queues, in the order they stand.
const QUEUES: [Which; 2] = [
    Which {
        name: "prs",
        title: "PR reviews",
        whose: "reviews of other people's PRs",
        mine: false,
    },
    Which {
        name: "mine",
        title: "My PRs",
        whose: "private reviews of your PRs",
        mine: true,
    },
];

/// A PR of the status, with whether it is one of yours (`myPrs`).
#[derive(Clone, Copy)]
struct Pr<'a> {
    value: &'a Value,
    mine: bool,
}

impl Pr<'_> {
    fn key(&self) -> String {
        key_of(self.value)
    }

    /// A review of it runs.
    fn runs(&self) -> bool {
        self.value["background"]["phase"] == "reviewing"
    }

    /// Its queue: a private review never goes among the reviews of others.
    fn mine(&self) -> bool {
        self.mine || truthy(&self.value["queued"]["private"])
    }
}

fn key_of(pr: &Value) -> String {
    format!("{}#{}", text(&pr["repo"]), pr["number"])
}

/// One row: the PR as the status gave it (or a stub for a pass with no card yet), whether its review runs, and what is
/// worked out for it.
struct Line<'a> {
    pr: Cow<'a, Value>,
    running: bool,
    mine: bool,
    /// A pass the status names with no card: its row opens nothing and has no presses.
    stub: bool,
    /// The later jobs of the same PR, said under its row.
    next: Vec<String>,
    place: String,
}

impl<'a> Line<'a> {
    fn new(pr: Cow<'a, Value>, mine: bool, running: bool, stub: bool) -> Self {
        let mine = mine || truthy(&pr["queued"]["private"]);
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
        key_of(&self.pr)
    }

    /// A Pause holds it, or is about to.
    fn held(&self) -> bool {
        let background = &self.pr["background"];
        truthy(&background["paused"]) || truthy(&background["pausing"])
    }

    /// It waits for a review of its own, so it has a place in your order.
    fn movable(&self) -> bool {
        !self.running && !self.stub && self.short().is_none()
    }

    /// The short pass its note or its background names.
    fn short(&self) -> Option<&'static Short> {
        let note = match self.running {
            true => &self.pr["background"],
            false => &self.pr["queued"],
        };
        SHORT.iter().find(|short| truthy(&note[short.key]))
    }
}

/// The PRs you can put in your own order, each queue apart, in the order they start: the ones that wait for a review of their
/// own (a short pass and a pass that runs have no place in it). The page keeps the same list in `queueKeys`.
struct Order {
    theirs: Vec<String>,
    mine: Vec<String>,
}

impl Order {
    fn of(lines: &[Line]) -> Order {
        let list = |mine: bool| -> Vec<String> {
            let mut keys: Vec<String> = Vec::new();
            for line in lines
                .iter()
                .filter(|line| line.movable() && line.mine == mine)
            {
                if !keys.contains(&line.key()) {
                    keys.push(line.key());
                }
            }
            keys
        };
        Order {
            theirs: list(false),
            mine: list(true),
        }
    }

    /// The move of `line` one place by `by` (-1 up, 1 down): the whole order after it and the key it puts first; null at the end
    /// of its queue, and for a row that takes no part in the order.
    fn step(&self, line: &Line, by: i64) -> Value {
        let own = if line.mine { &self.mine } else { &self.theirs };
        let key = line.key();
        let Some(at) = own.iter().position(|one| *one == key) else {
            return Value::Null;
        };
        let to = at as i64 + by;
        if to < 0 || to >= own.len() as i64 {
            return Value::Null;
        }
        let mut moved = own.clone();
        moved.swap(at, to as usize);
        let first = (moved[0] == key).then(|| key.clone());
        let order: Vec<&String> = match line.mine {
            true => self.theirs.iter().chain(&moved).collect(),
            false => moved.iter().chain(&self.mine).collect(),
        };
        json!({"order": order, "moved": first})
    }

    /// `{up, down}` for a row of the order, null for one that is not in it.
    fn moves(&self, line: &Line) -> Value {
        if !line.movable() {
            return Value::Null;
        }
        json!({"up": self.step(line, -1), "down": self.step(line, 1)})
    }
}

/// The Review queue.
pub struct ReviewQueue<'a> {
    answer: &'a Value,
    now: i64,
}

impl ReviewQueue<'_> {
    /// The queue from the status `answer`: `{queues, notes}`. A queue is `{name, title, workers, empty, bar, rows}`:
    /// `workers` is `{words, tip}` ("2 workers · 1 busy"), `empty` the words of a queue with no row (else null), `bar` the
    /// status bar's item `{words, tone}` (`blue` while a review runs, else `muted`). A row is `{key, repo, number, mine,
    /// stub, mark, place, what, why, tone, next, held, presses, opens}`: `mark` is `place`, `running` or `paused`, `place`
    /// its place in line ("–" when you ordered the queue and the server gives it none), `tone` is `amber` on a paused row,
    /// `next` the lines of its PR's later jobs, `held` what lets you carry on yourself while a limit holds it (or null),
    /// `presses` Pause or Resume and Stop on a running row, and `opens` the card its click shows (`reviews`, `mine`, or
    /// null for a pass with no card). `notes` say why nothing starts and how many passes ran today. A waiting row also has
    /// `move`: null when it takes no part in your order (a short pass), else `{up, down}`, each null at an end of its queue or
    /// `{order, moved}`: the keys of both queues as the move leaves them (the press `queue-order` sends) and the key it puts
    /// first, if it does. `workers` adds the stepper: `n`, and `less` and `more`, each `{on, tip}`. `placed` says you ordered
    /// the queue, so that Reset to automatic order has something to undo.
    pub fn window(answer: &Value, now: i64) -> Value {
        let queue = ReviewQueue { answer, now };
        let prs = queue.prs();
        let lines = queue.lines(&prs);
        let order = Order::of(&lines);
        let queues: Vec<Value> = QUEUES
            .iter()
            .map(|which| queue.json(which, &lines, &order))
            .collect();
        let placed = prs.iter().any(|pr| truthy(&pr.value["queued"]["placed"]));
        json!({"queues": queues, "notes": queue.notes(!lines.is_empty()), "placed": placed})
    }

    /// Every PR of the status: the ones of others, then yours.
    fn prs(&self) -> Vec<Pr<'_>> {
        let others = list(&self.answer["repos"])
            .iter()
            .flat_map(|repo| list(&repo["prs"]))
            .map(|value| Pr { value, mine: false });
        let mine = list(&self.answer["myPrs"])
            .iter()
            .map(|value| Pr { value, mine: true });
        others.chain(mine).collect()
    }

    /// The rows in the order the passes start: the reviews that run, then the PRs that wait, each queue in its order. A PR
    /// stands once: its later jobs are the lines under its first row. The places count in each queue.
    fn lines<'p>(&self, prs: &[Pr<'p>]) -> Vec<Line<'p>> {
        let waiting = self.waiting(prs);
        let mut top = [0_i64; 2];
        for line in &waiting {
            let at = usize::from(line.mine);
            top[at] = top[at].max(Self::server_place(line));
        }
        let queued: Vec<&Value> = prs
            .iter()
            .filter(|pr| truthy(&pr.value["queued"]))
            .map(|pr| pr.value)
            .collect();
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

    /// The place the server gave a waiting PR, 0 when it gave none.
    fn server_place(line: &Line) -> i64 {
        line.pr["queued"]["place"].as_i64().unwrap_or(0)
    }

    /// The reviews that run, the ones started first first and the ones a Pause holds last. A pass the status names with no
    /// card is a stub; one whose card was read before it began keeps its card and a link to it.
    fn running<'p>(&self, prs: &[Pr<'p>]) -> Vec<Line<'p>> {
        let named = list(&self.answer["background"]["running"])
            .iter()
            .map(|key| text(key).to_string());
        let mut keys: Vec<String> = Vec::new();
        for key in named.chain(prs.iter().filter(|pr| pr.runs()).map(Pr::key)) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        let mut lines: Vec<Line> = keys.iter().map(|key| self.pass(key, prs)).collect();
        let began = |line: &Line| {
            clock::parse(text(&line.pr["background"]["startedAt"])).unwrap_or(i64::MAX)
        };
        lines.sort_by_key(|line| (line.held(), began(line)));
        lines
    }

    /// The row of the review of `key` that runs.
    fn pass<'p>(&self, key: &str, prs: &[Pr<'p>]) -> Line<'p> {
        if let Some(pr) = prs.iter().find(|pr| pr.key() == key && pr.runs()) {
            return Line::new(Cow::Borrowed(pr.value), pr.mine, true, false);
        }
        if let Some(pr) = prs.iter().find(|pr| pr.key() == key) {
            let mut value = pr.value.clone();
            value["background"] = json!({"phase": "reviewing"});
            return Line::new(Cow::Owned(value), pr.mine, true, false);
        }
        let (repo, number) = key.split_once('#').unwrap_or((key, ""));
        let yours = list(&self.answer["background"]["runs"]["mine"])
            .iter()
            .any(|one| text(one) == key);
        let stub = json!({
            "repo": repo, "number": number.parse::<i64>().unwrap_or(0), "background": {"phase": "reviewing"},
        });
        Line::new(Cow::Owned(stub), yours, true, true)
    }

    /// The PRs that wait, each queue in the order its reviews start, those of others first.
    fn waiting<'p>(&self, prs: &[Pr<'p>]) -> Vec<Line<'p>> {
        let mut lines = Vec::new();
        for mine in [false, true] {
            let group: Vec<&Value> = prs
                .iter()
                .filter(|pr| truthy(&pr.value["queued"]) && pr.mine() == mine)
                .map(|pr| pr.value)
                .collect();
            let ordered = QueueOrder::of(&group);
            lines.extend(
                ordered
                    .into_iter()
                    .map(|pr| Line::new(Cow::Borrowed(pr), mine, false, false)),
            );
        }
        lines
    }

    /// A PR once: a later row of a PR that has an earlier one is dropped and named under the earlier row.
    fn fold<'p>(lines: impl Iterator<Item = Line<'p>>) -> Vec<Line<'p>> {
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

    /// One queue: its title, its workers, its status bar item and its rows.
    fn json(&self, which: &Which, lines: &[Line], order: &Order) -> Value {
        let own: Vec<&Line> = lines
            .iter()
            .filter(|line| line.mine == which.mine)
            .collect();
        let rows: Vec<Value> = own.iter().map(|line| self.row(line, order)).collect();
        let workers = Workers::of(self.answer, which.name);
        let (most, busy) = (workers.most(), workers.busy());
        let count = |wanted: &str| rows.iter().filter(|row| row["mark"] == wanted).count();
        let (state, tone) = match (count("running"), count("place")) {
            (0, 0) => ("idle".to_string(), "muted"),
            (0, queued) => (format!("{queued} queued"), "muted"),
            (running, _) => (format!("{running} running"), "blue"),
        };
        let number = plural(most.max(0) as u32, "worker");
        let tip = format!(
            "{number}: {busy} busy, {} free. Each worker is one Claude session on the {}, side by side; each one uses usage at the same time",
            (most - busy).max(0),
            which.whose
        );
        let top = self.answer["background"]["atOnceMost"]
            .as_i64()
            .unwrap_or(most);
        let step = |on: bool, tip: String| json!({"on": on, "tip": tip});
        json!({
            "name": which.name, "title": which.title,
            "workers": {
                "words": format!("{number} · {busy} busy"), "tip": tip, "n": most,
                "less": if most > 1 { step(true, "One worker less".into()) } else { step(false, "1 at least".into()) },
                "more": if most < top {
                    step(true, "One more worker: more usage at the same time, asks first".into())
                } else {
                    step(false, format!("{top} at most"))
                },
            },
            "empty": rows.is_empty().then_some("Nothing queued"),
            "bar": {"words": format!("{}: {state}, {number}", which.title), "tone": tone},
            "rows": rows,
        })
    }

    fn row(&self, line: &Line, order: &Order) -> Value {
        let pr = &*line.pr;
        let mark = match (line.running, truthy(&pr["background"]["paused"])) {
            (true, true) => "paused",
            (true, false) => "running",
            (false, _) => "place",
        };
        let what = format!("{} #{}", text(&pr["repo"]), pr["number"]);
        let what = match pr["lines"].as_u64() {
            Some(lines) => format!("{what} · {}", plural(lines as u32, "line")),
            None => what,
        };
        let tone = if line.running && line.held() {
            "amber"
        } else {
            "muted"
        };
        let presses = match (line.running, line.stub) {
            (true, false) => ReviewRun::presses(pr, line.mine),
            _ => json!([]),
        };
        let opens = match (line.stub, line.mine) {
            (true, _) => Value::Null,
            (false, true) => json!("mine"),
            (false, false) => json!("reviews"),
        };
        let held = if line.running || line.stub {
            Value::Null
        } else {
            ReviewGo::held(pr)
        };
        json!({
            "key": line.key(), "repo": pr["repo"], "number": pr["number"], "mine": line.mine, "stub": line.stub,
            "mark": mark, "place": line.place, "what": what, "why": self.why(line), "tone": tone, "next": line.next,
            "held": held, "presses": presses, "opens": opens, "move": order.moves(line),
        })
    }

    /// Why it runs as it does or waits: in the words of the card, then "private" for a review of your own PR.
    fn why(&self, line: &Line) -> String {
        let mut parts = match line.running {
            true => self.running_why(line),
            false => self.queued_why(line),
        };
        if line.mine {
            parts.push("private".to_string());
        }
        parts.join(" · ")
    }

    /// A review that runs: what it does, the step it is at and since when; one a Pause holds says where it goes on.
    fn running_why(&self, line: &Line) -> Vec<String> {
        let (pr, background) = (&*line.pr, &line.pr["background"]);
        if line.held() {
            return vec![MineState::held_why(background, self.now)];
        }
        let kind = line.short().map_or("Reviewing now", |short| short.running);
        let mut parts = vec![kind.to_string()];
        let lock = match truthy(&pr["lock"]) {
            true => &pr["lock"],
            false => &background["progress"],
        };
        match (lock["step"].as_i64(), lock["of"].as_i64()) {
            (Some(step), Some(of)) => parts.push(format!("step {step} of {of}")),
            (Some(step), None) => parts.push(format!("step {step}")),
            (None, _) if !truthy(&background["begunAt"]) => parts.push("starting".to_string()),
            (None, _) => {}
        }
        let since = said(&background["startedAt"], self.now);
        if !since.is_empty() {
            parts.push(format!("since {since}"));
        }
        parts
    }

    /// A PR that waits: what it waits for, in the order the card says it, else its reason.
    fn queued_why(&self, line: &Line) -> Vec<String> {
        let (pr, queued) = (&*line.pr, &line.pr["queued"]);
        let mut parts = Vec::new();
        if let Some(short) = line.short() {
            parts.push(short.queued.to_string());
        }
        if truthy(&queued["folderBusy"]) {
            let ahead = text(&queued["folderBusy"]).replacen('#', " #", 1);
            parts.push(format!("after {ahead}: one at a time in its own folder"));
        }
        let limit = Queue::of(pr, self.answer, self.now).filter(Queue::limited);
        if let Some(limit) = limit {
            parts.push(limit.limit());
        } else if truthy(&queued["quietUntil"]) {
            let until = said(&queued["quietUntil"], self.now);
            parts.push(match truthy(&queued["pushes"]) {
                true => format!("waits until you stop pushing, until {until}"),
                false => format!("waits for its author until {until}"),
            });
        } else if !truthy(&queued["place"])
            && !truthy(&queued["asked"])
            && (queued["why"] == "hours" || !hours_on(self.answer))
        {
            parts.push(format!("starts at {}", hours_start(self.answer)));
        }
        let front = truthy(&queued["front"]);
        if !truthy(&queued["placed"]) && (front || truthy(&queued["asked"])) {
            parts.push(
                if front {
                    "you sent it to the front"
                } else {
                    "Review now"
                }
                .to_string(),
            );
        }
        if truthy(&queued["retried"]) && !front {
            parts.push("once more (stopped at its time limit)".to_string());
        }
        if truthy(&queued["waitingSince"]) {
            let waited = span(text(&queued["waitingSince"]), self.now);
            parts.push(format!("waited {waited}, goes first"));
        }
        if parts.is_empty() {
            let reason = Some(text(&pr["reason"])).filter(|reason| !reason.is_empty());
            let reason = reason.filter(|_| !line.mine).unwrap_or("new push");
            parts.push(reason.to_string());
        }
        parts
    }

    /// The lines under the list: why nothing starts, while a row stands, and how many passes ran today under a daily limit.
    fn notes(&self, rows: bool) -> Vec<String> {
        let (background, watcher) = (&self.answer["background"], &self.answer["watcher"]);
        let why = match text(&background["why"]) {
            "" => "automatic review is off",
            why => why,
        };
        let note = if truthy(&watcher["off"]) {
            "The watcher is off: nothing starts until Power on".to_string()
        } else if truthy(&background["failing"]) {
            format!("Can't start yet: {}", text(&background["failing"]["why"]))
        } else if background["active"] == false {
            format!("Nothing starts by itself: {why}")
        } else if watcher["interval"].as_f64() == Some(0.0) {
            "Manual: the next one starts at a Check now".to_string()
        } else {
            String::new()
        };
        let limit = &self.answer["autoReview"];
        let today = match truthy(&limit["maxPerDay"]) {
            true => format!(
                "{} of {} passes today",
                limit["today"].as_i64().unwrap_or(0),
                limit["maxPerDay"]
            ),
            false => String::new(),
        };
        let mut notes = Vec::new();
        if rows && !note.is_empty() {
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
