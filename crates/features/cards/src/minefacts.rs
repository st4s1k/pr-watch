use prw_core::clock;
use serde_json::{json, Value};

use crate::did::Did;
use crate::mineentry::{list, said, text, truthy, Entry};

const MODEL_TIP: &str = "The model it runs with: Settings → Reviews, Model per review";
const NOTHING: &str = "Open terminal starts a closed review session again only while Claude Code still has it and its folder can be made again";
const NO_REVIEW: &str = "The next private review reads what is on GitHub.";
const LOCAL_ONLY: &str = "A push of what the review read locally needs no new review.";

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

    pub(crate) fn running(&self) -> bool {
        truthy(&self.pr["background"]) && self.pr["background"]["phase"] == "reviewing"
    }

    fn finished(&self) -> Option<&'a Value> {
        let past = &self.pr.0["past"];
        let pass = if truthy(&self.pr["background"]) {
            &self.pr.0["background"]["reviewed"]
        } else {
            &past["reviewed"]
        };
        (!self.running() && truthy(pass)).then_some(pass)
    }

    pub(crate) fn ran(&self) -> bool {
        self.finished()
            .is_some_and(|pass| !list(&pass["steps"]).is_empty())
    }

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

    pub(crate) fn json(&self) -> Value {
        json!({"mac": self.line(true), "phone": self.line(false)})
    }

    fn line(&self, local: bool) -> Value {
        let head = self.head();
        let (facts, mut notes) = self.session(local, &head);
        if let Some(hint) = self.hint() {
            notes.push(hint);
        }
        let review = self.byline();
        if let Some(pass) = self
            .finished()
            .filter(|pass| !list(&pass["steps"]).is_empty())
        {
            let at = review.map(Fact::at_for_done);
            let after: Vec<Fact> = at.into_iter().chain(facts).collect();
            json!({"mode": "done", "notes": each(&notes), "words": Self::words(pass), "facts": each(&after)})
        } else {
            let all: Vec<Fact> = review.into_iter().chain(facts).chain(notes).collect();
            let mode = if all.is_empty() { "none" } else { "line" };
            json!({"mode": mode, "notes": [], "words": "", "facts": each(&all)})
        }
    }

    fn head(&self) -> String {
        let review = &self.pr["review"];
        if self.pr.current() {
            short_sha(&review["head"])
        } else {
            String::new()
        }
    }

    fn words(pass: &Value) -> String {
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
        let sum = if skipped {
            text(&pass["title"]).to_string()
        } else {
            format!("{} steps", steps.len())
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
                let open = if left == n {
                    String::new()
                } else {
                    format!(", {left} open")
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
            phrases.push(vec![Piece::plain(Self::carried(&review["carried"]))]);
        }
        phrases
    }

    fn carried(carried: &Value) -> String {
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
        let pieces = if left == 0 {
            vec![Piece::plain(LOCAL_ONLY)]
        } else {
            let on_github = all
                .iter()
                .filter(|f| !truthy(&f["mark"]))
                .all(|f| truthy(&f["where"]));
            self.next(if on_github {
                "an edit of the PR"
            } else {
                "a push"
            })
        };
        Some(Fact::new("pushhint", "", pieces))
    }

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
        if *repo == false || answer["mineReview"]["on"] == false {
            vec![
                Piece::plain(format!("After {what}, ")),
                Piece::bold("Review now"),
                Piece::plain(" starts the next private review."),
            ]
        } else {
            vec![Piece::plain(format!(
                "The next private review starts after {what}."
            ))]
        }
    }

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
        facts.extend(provider_facts(truthy(&self.answer["bothProviders"]), past));
        if truthy(&past["ended"]) && !truthy(&past["open"]) {
            facts.push(Fact::meta(text(&past["ended"]), ""));
        }
        let notes = if truthy(&past["why"]) {
            vec![Fact::meta(
                format!("Nothing to reopen: {}", text(&past["why"])),
                NOTHING,
            )]
        } else {
            Vec::new()
        };
        (facts, notes)
    }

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
        facts.extend(provider_facts(
            truthy(&self.answer["bothProviders"]),
            background,
        ));
        if running && truthy(&background["asking"]) {
            let words = if local {
                format!(
                    "open the terminal to answer (tmux {})",
                    text(&background["name"])
                )
            } else {
                format!("open it to answer: {}", text(&background["attach"]))
            };
            facts.push(Fact::meta(words, &tip));
        } else if !running {
            let owes = truthy(&background["owes"]);
            let open = if owes {
                "open until it answers your session".to_string()
            } else {
                format!("questions until {closes}")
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
        let notes = if running || self.finished().is_some() {
            Vec::new()
        } else {
            vec![Fact::meta("review done", "")]
        };
        (facts, notes)
    }
}

fn more(a: &Value, b: &Value, strict: bool) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a > b || (!strict && (a - b).abs() < f64::EPSILON),
        _ => false,
    }
}

fn provider_facts(both: bool, holder: &Value) -> Vec<Fact> {
    if !both {
        return Vec::new();
    }
    let chain = list(&holder["sessions"]);
    if chain.len() > 1 {
        return chain
            .iter()
            .filter_map(|one| {
                let name = text(&one["cliName"]);
                if name.is_empty() {
                    return None;
                }
                let why = text(&one["cliWhy"]);
                Some(Fact::meta(name, if why.is_empty() { name } else { why }))
            })
            .collect();
    }
    let name = text(&holder["cliName"]);
    if name.is_empty() {
        return Vec::new();
    }
    let why = text(&holder["cliWhy"]);
    vec![Fact::meta(name, if why.is_empty() { name } else { why })]
}

fn short_sha(sha: &Value) -> String {
    text(sha).chars().take(7).collect()
}
