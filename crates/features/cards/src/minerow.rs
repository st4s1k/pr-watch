//! A PR of yours as one row of the My PRs band: the title, the state's mark and word, the words under it, its age,
//! and whether its card is open. Read from the entry of `myPrs` and the state `minestate` put on it; the template
//! (crates/features/pages/templates/my_prs.html) only writes it out. An opened card carries its steps (`minesteps`)
//! and its Not ready fold (`minefold`, its rows opened by `mineopens`) as you left it, then its Review row
//! (`minereview`).
use std::cmp::Ordering;

use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy, Entry};
use crate::minefacts::Facts;
use crate::minefold;
use crate::minego::MineGo;
use crate::mineopens;
use crate::minequeue::Queue;
use crate::minereview::MineReview;
use crate::minetell::MineTell;

/// The row's mark by the state's colour: amber needs you, red is yours to fix, blue moves. The rest waits.
const MARKS: [(&str, &str); 3] = [("amber", "you"), ("red", "fix"), ("blue", "run")];
/// The first open points whose state says them itself: the run and the queue.
const OWN_LINE: [&str; 2] = ["reviewing", "unreviewed"];

/// The words under the state's. Every key is there, so the template asks each one plainly.
#[derive(Default)]
struct Fact {
    text: String,
    link: Value,
    link_name: Value,
    /// How ready the PR is, as the Not ready fold says it: "ready", "review" or "not".
    ready: Value,
    left: Value,
    checks: bool,
    /// When the wait for your pushes ends: the page's clock keeps the text right.
    quiet: Value,
}

impl Fact {
    fn json(self) -> Value {
        json!({
            "text": self.text, "link": self.link, "linkName": self.link_name, "ready": self.ready,
            "left": self.left, "checks": self.checks, "quiet": self.quiet,
        })
    }
}

pub(crate) struct Row<'a> {
    pr: Entry<'a>,
}

impl<'a> Row<'a> {
    pub(crate) fn of(pr: &'a Value) -> Row<'a> {
        Row { pr: Entry(pr) }
    }

    /// "orders#12": the card's name in an address and in the page's memory.
    pub(crate) fn key(&self) -> String {
        format!("{}#{}", text(&self.pr["repo"]), self.pr["number"])
    }

    fn state(&self) -> &'a Value {
        &self.pr.0["mineState"]
    }

    /// What the card is about: the band counts its cards by it.
    pub(crate) fn kind(&self) -> &'a str {
        text(&self.state()["kind"])
    }

    pub(crate) fn needs(&self) -> bool {
        truthy(&self.state()["needs"])
    }

    /// How many decisions wait for you on it.
    fn calls(&self) -> usize {
        list(&self.pr["calls"]).len()
    }

    /// When the PR last moved, 0 when unknown.
    fn active(&self) -> i64 {
        let at = self.pr["activeAt"].as_str().and_then(clock::parse);
        at.unwrap_or(0)
    }

    /// The band's order: your calls first, the newest first; then by the state's rank, the newest first.
    pub(crate) fn order(&self, other: &Row) -> Ordering {
        let (mine, theirs) = (self.calls() > 0, other.calls() > 0);
        let newest = other.active().cmp(&self.active());
        let among_calls = match mine && theirs {
            true => newest,
            false => Ordering::Equal,
        };
        let rank = |row: &Row| row.state()["rank"].as_i64().unwrap_or(0);
        theirs
            .cmp(&mine)
            .then(among_calls)
            .then(rank(self).cmp(&rank(other)))
            .then(newest)
    }

    /// Whether the card is open: as you left it (`kept`: `true`, `false`, or an old row's `{open, kind}`, read by its open); else what needs you or waits for your
    /// call is open, the rest folded.
    pub(crate) fn open(&self, kept: Option<&Value>) -> bool {
        match kept {
            Some(kept) => truthy(kept.get("open").unwrap_or(kept)),
            None => self.needs() || self.calls() > 0,
        }
    }

    /// The state's own mark, else one by what moves: a review that runs or is paused, then the state's colour.
    fn mark(&self) -> &'a str {
        let state = self.state();
        let colour = text(&state["colour"]);
        let by_colour = || MARKS.iter().find(|(name, _)| *name == colour);
        match text(&state["mark"]) {
            "" if self.kind() == "reviewing" && colour != "red" => "run",
            "" => by_colour().map_or("idle", |(_, mark)| mark),
            own => own,
        }
    }

    /// The ready check's first open point is one the state says itself.
    fn own_line(&self) -> bool {
        let first = &self.pr["ready"]["line"]["items"][0];
        OWN_LINE.contains(&text(&first["kind"]))
    }

    /// The words under the state's, the first that fits: a wait mark's line; how ready a folded card is; where it
    /// waits in line; when its review ran. None for a line that shows only folded, and for nothing to say.
    fn fact(&self, answer: &Value, now: i64, open: bool) -> Option<Fact> {
        let (state, ready) = (self.state(), &self.pr["ready"]);
        if open && truthy(&state["shut"]) {
            return None;
        }
        let line = &state["line"];
        if truthy(line) {
            return Some(Fact {
                text: text(&line["text"]).to_string(),
                link: line["link"].clone(),
                link_name: line["linkName"].clone(),
                ..Fact::default()
            });
        }
        if truthy(ready) && !self.own_line() {
            let said = &ready["line"];
            let how = Some(text(&said["state"])).filter(|how| !how.is_empty());
            return (!open).then(|| Fact {
                ready: json!(how.unwrap_or("ready")),
                left: said["left"].clone(),
                checks: truthy(&said["checks"]),
                ..Fact::default()
            });
        }
        let number = format!("#{}", self.pr["number"]);
        let when = text(&state["when"]);
        let after = when.strip_prefix(number.as_str()).unwrap_or(when);
        let said = after.strip_prefix(" · ").unwrap_or(after);
        let ticks = Queue::of(&self.pr, answer, now).and_then(|queue| queue.ticks());
        (!said.is_empty()).then(|| Fact {
            text: said.to_string(),
            quiet: json!(ticks),
            ..Fact::default()
        })
    }

    /// The row as the template writes it; `open` controls whether `steps`, `fold` and `review` are filled,
    /// `fact_open` controls whether shut/ready row facts are hidden as on an expanded web card, and `kept` gives
    /// what you left kept by its key.
    pub(crate) fn json(
        &self,
        answer: &Value,
        now: i64,
        open: bool,
        fact_open: bool,
        kept: &dyn Fn(&str) -> Option<Value>,
    ) -> Value {
        let (pr, state) = (&self.pr, self.state());
        let (repo, number) = (text(&pr["repo"]), &pr["number"]);
        let moved = Some(self.active()).filter(|at| *at != 0);
        let age = moved.map(|at| (now - at).max(0));
        let limit = answer["limits"]["ageOld"].as_i64();
        let head: String = text(&pr["head"]).chars().take(7).collect();
        let fact = self.fact(answer, now, fact_open);
        let steps = if open { list(&pr["mineSteps"]) } else { &[] };
        let fold = match open {
            true => {
                let fold = minefold::kept(&pr["mineFold"], &self.key(), kept);
                mineopens::opened(fold, pr.0, answer, now, kept)
            }
            false => Value::Null,
        };
        let review = match open {
            true => MineReview::json(pr.0, answer, now, kept),
            false => Value::Null,
        };
        json!({
            "key": self.key(), "id": format!("mine-{repo}-{number}"), "repo": repo, "number": number,
            "title": pr["title"], "url": pr["url"], "lines": pr["lines"], "draft": truthy(&pr["draft"]),
            "head7": head, "stale": truthy(&pr["stale"]), "colour": state["colour"], "word": state["word"],
            "icon": state["icon"], "tip": state["title"], "mark": self.mark(), "calls": self.calls(),
            "activeAt": pr["activeAt"], "age": age.map(clock::span),
            "old": age.is_some_and(|age| age > limit.unwrap_or(clock::AGE_OLD)), "open": open,
            "fact": fact.map(Fact::json), "steps": steps, "fold": fold, "review": review,
            "autoFix": truthy(&pr["autoFix"]["on"]), "autoPush": truthy(&pr["fixPush"]["on"]),
            "ticket": pr["ticket"], "plan": [], "needs": self.needs(),
        })
    }

    /// What only the native window draws on a card, besides its row: the review button, Send all to my session, the session
    /// told with its moves, the ticket a wait for someone is set on and what the finished review did (`did`, the panel What it
    /// did opens, null with no pass kept).
    pub(crate) fn window_extras(&self, answer: &Value, now: i64) -> Value {
        let pr = &self.pr;
        json!({
            "go": MineGo::json(pr.0, answer, now), "sendAll": MineTell::of(pr.0).send_all(),
            "tell": MineTell::of(pr.0).json(), "waitTicket": text(&pr["wait"]["ticket"]),
            "did": Facts::of(pr.0, answer, now).did(&self.key()),
        })
    }
}
