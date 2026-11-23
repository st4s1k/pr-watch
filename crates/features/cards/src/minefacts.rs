//! The review's facts line of an opened My PRs card, as `prw` works it out: "✓ Reviewed in 6 min · 6 steps · 61
//! actions · at 4f1c2a0: 2 findings · Opus · questions until 14:41" after a finished pass, else one muted line. It
//! says which head was reviewed and what it found, what a push since did, the session's model, its questions' end and
//! who claimed it, and what starts the next review. Worked out as pieces (plain or bold), never HTML; a fact only the
//! Mac shows (the closed session's, the words to answer by) is in the Mac's line and not the phone's. The template
//! (`mine_review.html`) writes it out, as the page's `mineParts.reviewLine`, `cardSteps.line` and `sessionLine.brief`
//! did.
use prw_core::clock;
use serde_json::{json, Value};

use crate::did::Did;
use crate::mineentry::{list, said, text, truthy, Entry};

const MODEL_TIP: &str = "The model it runs with: Settings → Reviews, Model per review";
const NOTHING: &str = "Open terminal starts a closed review session again only while Claude Code still has it and its folder can be made again";
const NO_REVIEW: &str = "The next private review reads what is on GitHub.";
const LOCAL_ONLY: &str = "A push of what the review read locally needs no new review.";

/// One run of words of a fact: plain, or bold.
struct Piece {
    text: String,
    bold: bool,
}

impl Piece {
    fn plain(words: impl Into<String>) -> Piece {
        Piece {
            text: words.into(),
            bold: false,
        }
    }

    fn bold(words: &str) -> Piece {
        Piece {
            text: words.to_string(),
            bold: true,
        }
    }
}

/// One fact: the class its look is by (`meta`, `mfacts`, `pushhint`), its hover words and its pieces.
struct Fact {
    class: &'static str,
    title: String,
    pieces: Vec<Piece>,
}

impl Fact {
    fn new(class: &'static str, title: &str, pieces: Vec<Piece>) -> Fact {
        Fact {
            class,
            title: title.to_string(),
            pieces,
        }
    }

    fn meta(words: impl Into<String>, title: &str) -> Fact {
        Fact::new("meta", title, vec![Piece::plain(words)])
    }

    /// The review's fact on the ✓ line: "reviewed at 4f1c2a0" says "at 4f1c2a0" there.
    fn at_for_done(mut self) -> Fact {
        if let Some(first) = self.pieces.first_mut() {
            if let Some(rest) = first.text.strip_prefix("reviewed at ") {
                first.text = format!("at {rest}");
            }
        }
        self
    }

    fn json(&self) -> Value {
        let pieces: Vec<Value> = self
            .pieces
            .iter()
            .map(|piece| json!({"text": piece.text, "b": piece.bold}))
            .collect();
        json!({"class": self.class, "title": self.title, "pieces": pieces})
    }
}

fn each(facts: &[Fact]) -> Vec<Value> {
    facts.iter().map(Fact::json).collect()
}

/// The facts of one entry of `myPrs`; `answer` is the status (the review switches), `now` the time.
pub(crate) struct Facts<'a> {
    pr: Entry<'a>,
    answer: &'a Value,
    now: i64,
}

impl<'a> Facts<'a> {
    pub(crate) fn of(pr: &'a Value, answer: &'a Value, now: i64) -> Facts<'a> {
        Facts {
            pr: Entry(pr),
            answer,
            now,
        }
    }

    /// A review runs now.
    pub(crate) fn running(&self) -> bool {
        truthy(&self.pr["background"]) && self.pr["background"]["phase"] == "reviewing"
    }

    /// The pass that finished here: the session's, else the closed one's; none while a review runs.
    fn finished(&self) -> Option<&'a Value> {
        let past = &self.pr.0["past"];
        let pass = match truthy(&self.pr["background"]) {
            true => &self.pr.0["background"]["reviewed"],
            false => &past["reviewed"],
        };
        (!self.running() && truthy(pass)).then_some(pass)
    }

    /// The finished pass when it ran steps: What it did › and the ✓ line have something to show.
    pub(crate) fn ran(&self) -> bool {
        self.finished()
            .is_some_and(|pass| !list(&pass["steps"]).is_empty())
    }

    /// What it did, for the panel the card's What it did opens (`Did::panel`): the finished pass's steps and every row each
    /// recorded. Null when no pass with steps is kept.
    pub(crate) fn did(&self, key: &str) -> Value {
        let Some(pass) = self
            .finished()
            .filter(|pass| !list(&pass["steps"]).is_empty())
        else {
            return Value::Null;
        };
        let given = json!({"key": key, "running": false, "done": pass, "result": null});
        Did::panel(&given, self.now)
    }

    /// The line for a page on the Mac and for one on the phone.
    pub(crate) fn json(&self) -> Value {
        json!({"mac": self.line(true), "phone": self.line(false)})
    }

    /// The ✓ line with its words and facts, else a muted line of facts, else nothing.
    fn line(&self, local: bool) -> Value {
        let head = self.head();
        let (facts, mut notes) = self.session(local, &head);
        if let Some(hint) = self.hint() {
            notes.push(hint);
        }
        let review = self.byline();
        match self
            .finished()
            .filter(|pass| !list(&pass["steps"]).is_empty())
        {
            Some(pass) => {
                let at = review.map(|fact| fact.at_for_done());
                let after: Vec<Fact> = at.into_iter().chain(facts).collect();
                json!({"mode": "done", "notes": each(&notes), "words": self.words(pass), "facts": each(&after)})
            }
            None => {
                let all: Vec<Fact> = review.into_iter().chain(facts).chain(notes).collect();
                let mode = if all.is_empty() { "none" } else { "line" };
                json!({"mode": mode, "notes": [], "words": "", "facts": each(&all)})
            }
        }
    }

    /// The reviewed head the facts name, seven characters, "" when the review is not of this head.
    fn head(&self) -> String {
        let review = &self.pr["review"];
        match self.pr.current() {
            true => short_sha(&review["head"]),
            false => String::new(),
        }
    }

    /// "✓ Reviewed in 6 min · 6 steps · 61 actions": a skipped step names its pass's title instead of the steps.
    fn words(&self, pass: &Value) -> String {
        let steps = list(&pass["steps"]);
        let took = pass["endedAt"].as_str().and_then(clock::parse);
        let took = took.zip(pass["startedAt"].as_str().and_then(clock::parse));
        let took = took
            .map(|(end, start)| end - start)
            .filter(|took| *took >= 0);
        let actions: i64 = steps
            .iter()
            .map(|step| step["actions"].as_i64().unwrap_or(0))
            .sum();
        let skipped = steps.iter().any(|step| step["state"] == "skipped");
        let sum = match skipped {
            true => text(&pass["title"]).to_string(),
            false => format!("{} steps", steps.len()),
        };
        let reviewed = match took {
            Some(secs) => format!("Reviewed in {}", clock::span(secs)),
            None => "Reviewed".to_string(),
        };
        let counted = match actions {
            0 => String::new(),
            1 => "1 action".to_string(),
            many => format!("{many} actions"),
        };
        let words = [reviewed, sum, counted];
        let said: Vec<&str> = words
            .iter()
            .map(String::as_str)
            .filter(|word| !word.is_empty())
            .collect();
        said.join(" · ")
    }

    /// What the review says of itself, as one fact: "reviewed at 4f1c2a0: 3 findings, 1 open · no ticket", what a push
    /// since did, or that the head is not reviewed. None with nothing to say.
    fn byline(&self) -> Option<Fact> {
        let (pr, review) = (&self.pr, &self.pr["review"]);
        let mut phrases: Vec<Vec<Piece>> = Vec::new();
        if self.running() && truthy(&pr["background"]["asking"]) {
            phrases.push(vec![Piece::plain("may be waiting for your answer")]);
        }
        if pr.current() {
            phrases.extend(self.reviewed(review));
        } else if truthy(review) {
            phrases.push(self.stale(review));
        }
        let mut pieces: Vec<Piece> = Vec::new();
        for (at, phrase) in phrases.into_iter().enumerate() {
            if at > 0 {
                pieces.push(Piece::plain(" · "));
            }
            pieces.extend(phrase);
        }
        (!pieces.is_empty()).then(|| Fact::new("mfacts", "", pieces))
    }

    /// The phrases of a review of this head: what it found, what a push since changed, a carried review.
    fn reviewed(&self, review: &Value) -> Vec<Vec<Piece>> {
        let all = list(&review["findings"]);
        let left = all.iter().filter(|f| !truthy(&f["mark"])).count();
        let local = all.iter().filter(|f| f["mark"] == "fixed locally").count();
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let found = match (
            all.len(),
            self.pr["mineState"]["kind"] == "findings" && left == all.len(),
        ) {
            (0, _) => ": nothing found".to_string(),
            (_, true) => String::new(),
            (n, false) => {
                let open = if left != n {
                    format!(", {left} open")
                } else {
                    String::new()
                };
                let fixed = if local > 0 {
                    format!(", {local} fixed locally")
                } else {
                    String::new()
                };
                format!(": {n} finding{}{open}{fixed}", plural(n))
            }
        };
        let head = short_sha(&review["head"]);
        let mut phrases = vec![vec![Piece::plain(format!("reviewed at {head}{found}"))]];
        if truthy(&review["noTicket"]) {
            phrases.push(vec![Piece::plain("no ticket")]);
        }
        if truthy(&review["previousHead"]) {
            let fresh = all.iter().filter(|f| f["since"] == "new").count();
            let fixed = list(&review["fixed"]).len();
            let recheck = if truthy(&review["recheck"]) {
                "recheck "
            } else {
                ""
            };
            let since = short_sha(&review["previousHead"]);
            phrases.push(vec![Piece::plain(format!(
                "{recheck}since {since}: {fixed} fixed, {fresh} new"
            ))]);
        }
        if truthy(&review["carried"]) {
            phrases.push(vec![Piece::plain(self.carried(&review["carried"]))]);
        }
        phrases
    }

    fn carried(&self, carried: &Value) -> String {
        if truthy(&carried["local"]) {
            return "reviewed before the push".to_string();
        }
        let base = match text(&carried["base"]) {
            "" => "main",
            named => named,
        };
        let (from, main) = (short_sha(&carried["from"]), short_sha(&carried["main"]));
        format!("carried over from {from} after a rebase on {base} {main}")
    }

    /// A review of an earlier head: what changed since, and what Review now would do.
    fn stale(&self, review: &Value) -> Vec<Piece> {
        let (pr, head) = (&self.pr, short_sha(&review["head"]));
        let what = if truthy(&pr["changedSince"]) {
            format!("{} since the review of {head}", text(&pr["changedSince"]))
        } else if truthy(&pr["edited"]) {
            format!("title or description edited since the review of {head}")
        } else {
            format!("pushed since the review of {head}")
        };
        let mut pieces = vec![Piece::plain(what)];
        if pr["mineState"]["kind"] == "unreviewed" {
            let again = truthy(&pr["edited"]) || truthy(&pr["changedSince"]);
            let target = if again {
                "it again".to_string()
            } else {
                short_sha(&pr["head"])
            };
            pieces.push(Piece::plain(": "));
            pieces.push(Piece::bold("Review now"));
            pieces.push(Piece::plain(format!(" reviews {target}")));
        }
        pieces
    }

    /// What the next push starts, said once the review left open findings or fixed ones locally.
    fn hint(&self) -> Option<Fact> {
        let (pr, review) = (&self.pr, &self.pr["review"]);
        let note = &pr["thread"]["tell"];
        let claim_note = note["state"] == "none" && truthy(&note["waits"]);
        if !pr.current() || claim_note {
            return None;
        }
        let all = list(&review["findings"]);
        let left = all.iter().filter(|f| !truthy(&f["mark"])).count();
        let local = all.iter().any(|f| f["mark"] == "fixed locally");
        if left == 0 && !local {
            return None;
        }
        let pieces = match left {
            0 => vec![Piece::plain(LOCAL_ONLY)],
            _ => {
                let on_github = all
                    .iter()
                    .filter(|f| !truthy(&f["mark"]))
                    .all(|f| truthy(&f["where"]));
                self.next(if on_github {
                    "an edit of the PR"
                } else {
                    "a push"
                })
            }
        };
        Some(Fact::new("pushhint", "", pieces))
    }

    /// What a push (or an edit) starts: a pass by itself, Review now, or neither.
    fn next(&self, what: &str) -> Vec<Piece> {
        let (answer, pr) = (self.answer, &self.pr);
        let (auto, lines) = (&answer["autoReview"], &pr["lines"]);
        let too_big = truthy(&auto["maxLines"]) && more(lines, &auto["maxLines"], true);
        let busy = truthy(&auto["maxPerDay"]) && more(&auto["today"], &auto["maxPerDay"], false);
        if !truthy(&answer["background"]["active"]) || too_big || busy {
            return vec![Piece::plain(NO_REVIEW)];
        }
        let repo = list(&answer["repos"])
            .iter()
            .find(|repo| repo["name"] == pr["repo"])
            .map_or(&Value::Null, |repo| &repo["autoReview"]);
        match *repo == false || answer["mineReview"]["on"] == false {
            true => vec![
                Piece::plain(format!("After {what}, ")),
                Piece::bold("Review now"),
                Piece::plain(" starts the next private review."),
            ],
            false => vec![Piece::plain(format!(
                "The next private review starts after {what}."
            ))],
        }
    }

    /// The session's facts and notes: its model, its questions' end, who claimed it; or the closed one's, on the Mac.
    fn session(&self, local: bool, head: &str) -> (Vec<Fact>, Vec<Fact>) {
        let (background, past) = (&self.pr["background"], &self.pr["past"]);
        if truthy(background) {
            return self.open_session(background, local);
        }
        if !truthy(past) || !local {
            return (Vec::new(), Vec::new());
        }
        let past_head = match (
            truthy(&past["head"]),
            text(&past["head"]).chars().take(7).eq(head.chars()),
        ) {
            (true, false) => format!("review of {} · ", text(&past["head"])),
            _ => String::new(),
        };
        let mut facts = vec![Fact::meta(
            format!("{past_head}{}", said(&past["at"], self.now)),
            "",
        )];
        if truthy(&past["ended"]) && !truthy(&past["open"]) {
            facts.push(Fact::meta(text(&past["ended"]), ""));
        }
        let notes = match truthy(&past["why"]) {
            true => vec![Fact::meta(
                format!("Nothing to reopen: {}", text(&past["why"])),
                NOTHING,
            )],
            false => Vec::new(),
        };
        (facts, notes)
    }

    /// A session the watcher started: its model, asking or open for questions, who claimed the pass.
    fn open_session(&self, background: &Value, local: bool) -> (Vec<Fact>, Vec<Fact>) {
        let running = self.running();
        let closes = said(&background["closesAt"], self.now);
        let tip = match (running, truthy(&background["endsAt"])) {
            (true, true) => format!(
                "{} in a terminal opens it; stopped at {} if still running",
                text(&background["attach"]),
                said(&background["endsAt"], self.now)
            ),
            _ => format!("{} in a terminal opens it", text(&background["attach"])),
        };
        let mut facts = Vec::new();
        if truthy(&background["model"]) {
            facts.push(Fact::meta(text(&background["model"]), MODEL_TIP));
        }
        if running && truthy(&background["asking"]) {
            let words = match local {
                true => format!(
                    "open the terminal to answer (tmux {})",
                    text(&background["name"])
                ),
                false => format!("open it to answer: {}", text(&background["attach"])),
            };
            facts.push(Fact::meta(words, &tip));
        } else if !running {
            let owes = truthy(&background["owes"]);
            let open = match owes {
                true => "open until it answers your session".to_string(),
                false => format!("questions until {closes}"),
            };
            facts.push(Fact::meta(open, &tip));
        }
        let claim = &self.pr["claim"];
        if truthy(claim) {
            let session = text(&claim["session"]);
            let title = format!(
                "Session {session} claimed this pass at {}",
                said(&claim["at"], self.now)
            );
            let id: String = session.chars().take(8).collect();
            facts.push(Fact::meta(format!("by session {id}"), &title));
        }
        let notes = match running || self.finished().is_some() {
            true => Vec::new(),
            false => vec![Fact::meta("review done", "")],
        };
        (facts, notes)
    }
}

/// `a > b` (`a >= b` when `strict` is false) for two numbers; false when either is none, as the page's comparison.
fn more(a: &Value, b: &Value, strict: bool) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a > b || (!strict && a == b),
        _ => false,
    }
}

/// A sha as the page says it, its first seven characters.
fn short_sha(sha: &Value) -> String {
    text(sha).chars().take(7).collect()
}
