use prw_answers::did::DidPanel;
use prw_answers::mineparts::{FactLine, ReviewFact, ReviewFactPiece, ReviewFacts};
use serde_json::Value;

use crate::did::Did;
use crate::mineentry::{list, said, text, truthy, Entry};
use crate::minequeue::reviews_start_for;

const NO_REVIEW: &str = "The next private review reads what is on GitHub.";
const LOCAL_ONLY: &str = "A push of what the review read locally needs no new review.";

fn plain_piece(words: impl Into<String>) -> ReviewFactPiece {
    ReviewFactPiece {
        text: words.into(),
        b: false,
    }
}

fn bold_piece(words: &str) -> ReviewFactPiece {
    ReviewFactPiece {
        text: words.to_string(),
        b: true,
    }
}

fn plain_fact(words: impl Into<String>) -> ReviewFact {
    ReviewFact {
        pieces: vec![plain_piece(words)],
    }
}

fn at_for_done(mut fact: ReviewFact) -> ReviewFact {
    if let Some(first) = fact.pieces.first_mut() {
        if let Some(rest) = first.text.strip_prefix("reviewed at ") {
            first.text = format!("at {rest}");
        }
    }
    fact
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
        let pass = &self.pr.0["past"]["reviewed"];
        (!self.running() && truthy(pass)).then_some(pass)
    }

    pub(crate) fn did(&self, key: &str) -> Option<DidPanel> {
        let pass = self
            .finished()
            .filter(|pass| !list(&pass["steps"]).is_empty())?;
        Some(Did::of_parts(key.to_string(), false, pass, None, self.now))
    }

    pub(crate) fn typed(&self) -> ReviewFacts {
        ReviewFacts { mac: self.line() }
    }

    fn line(&self) -> FactLine {
        let head = self.head();
        let (facts, mut notes) = self.session(&head);
        if let Some(hint) = self.hint() {
            notes.push(hint);
        }
        let review = self.byline();
        if self
            .finished()
            .is_some_and(|pass| !list(&pass["steps"]).is_empty())
        {
            let at = review.map(at_for_done);
            let after: Vec<ReviewFact> = at.into_iter().chain(facts).collect();
            FactLine {
                mode: "done".into(),
                facts: after,
            }
        } else {
            let all: Vec<ReviewFact> = review.into_iter().chain(facts).chain(notes).collect();
            let mode = if all.is_empty() { "none" } else { "line" };
            FactLine {
                mode: mode.into(),
                facts: all,
            }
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

    fn byline(&self) -> Option<ReviewFact> {
        let (pr, review) = (&self.pr, &self.pr["review"]);
        let mut phrases: Vec<Vec<ReviewFactPiece>> = Vec::new();
        if self.running() && truthy(&pr["background"]["asking"]) {
            phrases.push(vec![plain_piece("may be waiting for your answer")]);
        }
        if pr.current() {
            phrases.extend(self.reviewed(review));
        } else if truthy(review) {
            phrases.push(self.stale(review));
        }
        let mut pieces: Vec<ReviewFactPiece> = Vec::new();
        for (at, phrase) in phrases.into_iter().enumerate() {
            if at > 0 {
                pieces.push(plain_piece(" · "));
            }
            pieces.extend(phrase);
        }
        (!pieces.is_empty()).then_some(ReviewFact { pieces })
    }

    fn reviewed(&self, review: &Value) -> Vec<Vec<ReviewFactPiece>> {
        let all = list(&review["findings"]);
        let left = self.pr.found_findings().len();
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
        let mut phrases = vec![vec![plain_piece(format!("reviewed at {head}{found}"))]];
        if truthy(&review["noTicket"]) {
            phrases.push(vec![plain_piece("no ticket")]);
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
            phrases.push(vec![plain_piece(format!(
                "{recheck}since {since}: {fixed} fixed, {fresh} new"
            ))]);
        }
        if truthy(&review["carried"]) {
            phrases.push(vec![plain_piece(Self::carried(&review["carried"]))]);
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

    fn stale(&self, review: &Value) -> Vec<ReviewFactPiece> {
        let (pr, head) = (&self.pr, short_sha(&review["head"]));
        let what = if truthy(&pr["changedSince"]) {
            format!("{} since the review of {head}", text(&pr["changedSince"]))
        } else if truthy(&pr["edited"]) {
            format!("title or description edited since the review of {head}")
        } else {
            format!("pushed since the review of {head}")
        };
        let mut pieces = vec![plain_piece(what)];
        if pr["mineState"]["kind"] == "unreviewed" {
            let again = truthy(&pr["edited"]) || truthy(&pr["changedSince"]);
            let target = if again {
                "it again".to_string()
            } else {
                short_sha(&pr["head"])
            };
            pieces.push(plain_piece(": "));
            pieces.push(bold_piece("Review now"));
            pieces.push(plain_piece(format!(" reviews {target}")));
        }
        pieces
    }

    fn hint(&self) -> Option<ReviewFact> {
        let (pr, review) = (&self.pr, &self.pr["review"]);
        if !pr.current() {
            return None;
        }
        let left = self.pr.found_findings();
        let local = list(&review["findings"])
            .iter()
            .any(|f| f["mark"] == "fixed locally");
        if left.is_empty() && !local {
            return None;
        }
        let pieces = if left.is_empty() {
            vec![plain_piece(LOCAL_ONLY)]
        } else {
            let on_github = left.iter().all(|f| truthy(&f["where"]));
            self.next(if on_github {
                "an edit of the PR"
            } else {
                "a push"
            })
        };
        Some(ReviewFact { pieces })
    }

    fn next(&self, what: &str) -> Vec<ReviewFactPiece> {
        let (answer, pr) = (self.answer, &self.pr);
        let (auto, lines) = (&answer["autoReview"], &pr["lines"]);
        let too_big = truthy(&auto["maxLines"]) && more(lines, &auto["maxLines"], true);
        let busy = truthy(&auto["maxPerDay"]) && more(&auto["today"], &auto["maxPerDay"], false);
        if !reviews_start_for(pr, answer) || too_big || busy {
            return vec![plain_piece(NO_REVIEW)];
        }
        if pr["autoReview"]["on"] == false {
            vec![
                plain_piece(format!("After {what}, ")),
                bold_piece("Review now"),
                plain_piece(" starts the next private review."),
            ]
        } else {
            vec![plain_piece(format!(
                "The next private review starts after {what}."
            ))]
        }
    }

    fn session(&self, head: &str) -> (Vec<ReviewFact>, Vec<ReviewFact>) {
        let (background, past) = (&self.pr["background"], &self.pr["past"]);
        if truthy(background) {
            return (self.open_session(background), Vec::new());
        }
        if !truthy(past) {
            return (Vec::new(), Vec::new());
        }
        let past_head = match (
            truthy(&past["head"]),
            text(&past["head"]).chars().take(7).eq(head.chars()),
        ) {
            (true, false) => format!("review of {} · ", text(&past["head"])),
            _ => String::new(),
        };
        let mut facts = vec![plain_fact(format!(
            "{past_head}{}",
            said(&past["at"], self.now)
        ))];
        facts.extend(provider_facts(truthy(&self.answer["bothProviders"]), past));
        if truthy(&past["ended"]) && !truthy(&past["open"]) {
            facts.push(plain_fact(text(&past["ended"])));
        }
        let notes = if truthy(&past["why"]) {
            vec![plain_fact(format!(
                "Nothing to reopen: {}",
                text(&past["why"])
            ))]
        } else {
            Vec::new()
        };
        (facts, notes)
    }

    fn open_session(&self, background: &Value) -> Vec<ReviewFact> {
        let mut facts = Vec::new();
        if truthy(&background["model"]) {
            facts.push(plain_fact(text(&background["model"])));
        }
        facts.extend(provider_facts(
            truthy(&self.answer["bothProviders"]),
            background,
        ));
        if truthy(&background["asking"]) {
            facts.push(plain_fact("open the terminal to answer"));
        }
        let claim = &self.pr["claim"];
        if truthy(claim) {
            let id: String = text(&claim["session"]).chars().take(8).collect();
            facts.push(plain_fact(format!("by session {id}")));
        }
        facts
    }
}

fn more(a: &Value, b: &Value, strict: bool) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a > b || (!strict && (a - b).abs() < f64::EPSILON),
        _ => false,
    }
}

fn provider_facts(both: bool, holder: &Value) -> Vec<ReviewFact> {
    if !both {
        return Vec::new();
    }
    let chain = list(&holder["sessions"]);
    let holders = if chain.len() > 1 {
        chain
    } else {
        std::slice::from_ref(holder)
    };
    holders
        .iter()
        .map(|one| text(&one["cliName"]))
        .filter(|name| !name.is_empty())
        .map(plain_fact)
        .collect()
}

fn short_sha(sha: &Value) -> String {
    text(sha).chars().take(7).collect()
}
