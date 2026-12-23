use prw_answers::did::{DidPanel, DidResult};
use prw_answers::mineparts::{AutoReviewLine, BlockedLine};
use prw_answers::myprs::Run;
use prw_answers::reviews::{
    Approve, CardPill, CardRun, CardTone, MorePill, QueuedLine, ReviewCard as ReviewCardAnswer,
    ReviewStage, Said, StageAt,
};
use prw_types::capital::capital;
use prw_types::clock;
use prw_types::whole::Whole;
use serde_json::Value;

use crate::did::Did;
use crate::mineentry::{list, said, text, truthy};
use crate::minequeue::{hours_start, queued_review_starts};
use crate::pageheader::PageHeader;
use crate::reviewgo::ReviewGo;
use crate::reviewrun::ReviewRun;

const SHOWN: usize = 3;
const MODEL_TIP: &str = "The model it runs with: Settings › AI provider › Model per kind";
const NOTHING: &str = "Open terminal starts a closed review session again only while the CLI still has it and its folder can be made again";
pub(crate) const COMMENTS_WHY: &str = ": the review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request";

struct Outcome {
    tone: CardTone,
    words: String,
}

impl Outcome {
    fn found(open: u64) -> Outcome {
        match open {
            0 => Outcome {
                tone: CardTone::Green,
                words: "Nothing found".to_string(),
            },
            1 => Outcome {
                tone: CardTone::Amber,
                words: "1 finding".to_string(),
            },
            many => Outcome {
                tone: CardTone::Amber,
                words: format!("{many} findings"),
            },
        }
    }
}

struct Stage;

impl Stage {
    fn active(at: StageAt, verdict: &str, tone: CardTone) -> ReviewStage {
        ReviewStage {
            at,
            verdict: verdict.to_string(),
            tone,
            live: false,
            done: false,
        }
    }

    fn live() -> ReviewStage {
        ReviewStage {
            at: StageAt::Review,
            verdict: "Approved".to_string(),
            tone: CardTone::Blue,
            live: true,
            done: false,
        }
    }

    fn done() -> ReviewStage {
        ReviewStage {
            at: StageAt::Verdict,
            verdict: "Approved".to_string(),
            tone: CardTone::Green,
            live: false,
            done: true,
        }
    }
}

fn item(words: impl Into<String>, tone: CardTone, tip: impl Into<String>) -> Said {
    Said {
        words: words.into(),
        tone,
        tip: tip.into(),
    }
}

fn pill(words: &str, tone: CardTone, url: Option<String>, tip: &str) -> CardPill {
    CardPill {
        words: words.to_string(),
        tone,
        url,
        tip: tip.to_string(),
        busy: false,
        folded: false,
    }
}

fn url_of(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

fn stops_of(pr: &Value) -> Vec<String> {
    list(&pr["stops"])
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

pub(crate) fn auto_review_of(pr: &Value) -> Option<AutoReviewLine> {
    let line = &pr["autoReview"];
    line.is_object().then(|| AutoReviewLine {
        on: truthy(&line["on"]),
        words: text(&line["words"]).to_string(),
    })
}

pub(crate) fn merge_after_of(pr: &Value) -> Option<BlockedLine> {
    let line = &pr["mergeAfter"];
    line.is_object().then(|| BlockedLine {
        lead: text(&line["lead"]).to_string(),
        key: text(&line["key"]).to_string(),
        url: text(&line["url"]).to_string(),
        rest: text(&line["rest"]).to_string(),
        text: text(&line["text"]).to_string(),
        hover: text(&line["hover"]).to_string(),
    })
}

#[derive(Clone, Copy)]
pub(crate) struct Runs {
    pub(crate) live: bool,
    pub(crate) shown: bool,
}

pub(crate) struct ReviewCard<'a> {
    pr: &'a Value,
    header: &'a PageHeader,
    cards: &'a Value,
    band: &'a str,
    runs: Runs,
    now: i64,
}

impl<'a> ReviewCard<'a> {
    pub(crate) fn of(
        pr: &'a Value,
        header: &'a PageHeader,
        cards: &'a Value,
        band: &'a str,
        runs: Runs,
        now: i64,
    ) -> Option<ReviewCardAnswer> {
        if band == "draft" {
            return None;
        }
        let card = ReviewCard {
            pr,
            header,
            cards,
            band,
            runs,
            now,
        };
        let go = card.go();
        if band == "not_reviewed" && pr["state"] == "held" {
            return Some(ReviewCardAnswer {
                go: go.go(),
                stamp: go.stamp(),
                auto_review: auto_review_of(pr),
                merge_after: merge_after_of(pr),
                stage: Stage::active(StageAt::Queued, "Approved", CardTone::Amber),
                ..ReviewCardAnswer::default()
            });
        }
        let (pills, more) = card.pills();
        let queued = go.queued();
        let stage = card.stage(queued.as_ref());
        Some(ReviewCardAnswer {
            pills,
            more,
            notes: card.notes(),
            line: card.line(),
            session: card.session(),
            gone: card.gone(),
            approve: card.approve(),
            run: card.run(),
            did: card.did(),
            go: go.go(),
            resume: go.resume(),
            queued,
            quiet: go.quiet(),
            stops: stops_of(pr),
            stamp: go.stamp(),
            auto_review: auto_review_of(pr),
            merge_after: merge_after_of(pr),
            stage,
        })
    }

    fn go(&self) -> ReviewGo<'a> {
        ReviewGo::new(self.pr, self.header, self.cards, self.runs, self.now)
    }

    fn has_line(&self) -> bool {
        (self.band == "in_review"
            && !matches!(
                text(&self.pr["tag"]["words"]),
                "Queued" | "Reviewing" | "Asks you"
            ))
            || (self.band == "not_reviewed" && self.pr["state"] != "held")
            || self.band == "approved"
    }

    fn pills(&self) -> (Vec<CardPill>, Option<MorePill>) {
        let pr = self.pr;
        let mut pills = Vec::new();
        if pr["staleMain"]["state"] == "red" {
            let tip = match text(&pr["staleMain"]["text"]) {
                "" => "Stale main: update this branch",
                said => said,
            };
            pills.push(pill("Stale main", CardTone::Red, url_of(&pr["url"]), tip));
        }
        if pr["reviewDecision"] == "CHANGES_REQUESTED" {
            let tip = "The change request, on GitHub";
            pills.push(pill(
                "Changes requested",
                CardTone::Plain,
                url_of(&pr["changesUrl"]),
                tip,
            ));
        }
        if truthy(&pr["behindMain"]["conflicts"]) {
            pills.push(pill("Conflicts", CardTone::Red, None, ""));
        }
        let failing = list(&pr["ci"]["failing"]);
        for (at, check) in failing.iter().enumerate() {
            let required = truthy(&check["required"]);
            let tone = if required {
                CardTone::Red
            } else {
                CardTone::Amber
            };
            let tip = format!(
                "{} failed. {}",
                text(&check["name"]),
                Self::needed(required)
            );
            let mut one = pill(text(&check["name"]), tone, url_of(&check["url"]), &tip);
            one.folded = at >= SHOWN;
            pills.push(one);
        }
        if pr["ci"]["state"] == "running" {
            let mut one = pill(
                "Checks running",
                CardTone::Plain,
                Some(format!("{}/checks", text(&pr["url"]))),
                "The PR's checks, on GitHub",
            );
            one.busy = true;
            pills.push(one);
        }
        let (base, main) = (text(&pr["base"]), text(&pr["defaultBranch"]));
        if !base.is_empty() && !main.is_empty() && base != main {
            pills.push(pill(&format!("→ {base}"), CardTone::Plain, None, ""));
        }
        if let Some(words) = self.level_words().filter(|_| !self.says_comments_only()) {
            pills.push(pill(words, CardTone::Plain, None, &self.level_tip()));
        }
        (pills, Self::more(failing))
    }

    fn needed(required: bool) -> &'static str {
        if required {
            "GitHub requires it: it blocks the merge"
        } else {
            "Not required: it does not block the merge"
        }
    }

    fn more(failing: &[Value]) -> Option<MorePill> {
        let rest = failing.get(SHOWN..).unwrap_or_default();
        if rest.is_empty() {
            return None;
        }
        let names: Vec<String> = rest
            .iter()
            .map(|check| {
                let required = if truthy(&check["required"]) {
                    "required"
                } else {
                    "not required"
                };
                format!("{} ({required})", text(&check["name"]))
            })
            .collect();
        let red = rest.iter().any(|check| truthy(&check["required"]));
        Some(MorePill {
            words: format!("+{} more", rest.len()),
            less: "Show less".into(),
            tip: names.join(", "),
            less_tip: "Show the first 3 only".into(),
            tone: if red { CardTone::Red } else { CardTone::Amber },
        })
    }

    fn level_words(&self) -> Option<&'static str> {
        match text(&self.pr["level"]) {
            "comments" => Some("Comments only"),
            "none" => Some("Not reviewed"),
            _ => None,
        }
    }

    fn says_comments_only(&self) -> bool {
        self.has_line() && self.pr["level"] == "comments"
    }

    fn level_tip(&self) -> String {
        let pr = self.pr;
        let comments = if pr["level"] == "comments" {
            COMMENTS_WHY
        } else {
            ""
        };
        let level = self.level_words().unwrap_or_default();
        format!(
            "{} → {level}{comments} (Settings › Repos & rules › Rules)",
            text(&pr["levelWhy"])
        )
    }

    fn notes(&self) -> String {
        let pr = self.pr;
        let queued = &pr["queued"];
        if self.runs.live || self.go().asked() {
            return String::new();
        }
        if truthy(queued) && queued_review_starts(pr, self.header) {
            return self.waiting(queued);
        }
        String::new()
    }

    fn waiting(&self, queued: &Value) -> String {
        if truthy(&queued["quietUntil"]) {
            return self.quiet(queued);
        }
        if queued["why"] == "hours" {
            return format!("review: at {}, in the background", hours_start(self.header));
        }
        if truthy(&queued["retried"]) {
            return "review: once more in the background (stopped at its time limit)".to_string();
        }
        let waited = clock::parse(text(&queued["waitingSince"]))
            .map(|since| format!(" · waited {}, goes first", clock::span(self.now - since)));
        format!(
            "review: next in the background{}",
            waited.unwrap_or_default()
        )
    }

    fn quiet(&self, queued: &Value) -> String {
        let until = clock::parse(text(&queued["quietUntil"]));
        if until.is_none_or(|until| until <= self.now) {
            return "review: next in the background".to_string();
        }
        let count = |key: &str| Whole::of(queued[key].as_f64().unwrap_or(0.0));
        let (unanswered, open) = (count("unanswered"), count("open"));
        let at = said(&queued["quietUntil"], self.now);
        let what = match (unanswered, open) {
            (0, _) | (_, 0) => "waits for the author".to_string(),
            (_, 1) => "waits: your comment unanswered".to_string(),
            (unanswered, open) => format!("waits: {unanswered} of your {open} comments unanswered"),
        };
        if self.header.watcher.manual {
            format!("{what} · starts at a Check now once all are answered, or from {at}")
        } else {
            format!("{what} · starts by {at} at the latest")
        }
    }

    fn result(&self) -> Option<Outcome> {
        let pr = self.pr;
        if !truthy(&pr["past"]) {
            return None;
        }
        if truthy(&pr["readyAt"]) || truthy(&pr["myOpenThreads"]) {
            let open = if truthy(&pr["readyAt"]) {
                0
            } else {
                pr["myOpenThreads"].as_u64().unwrap_or(0)
            };
            return Some(Outcome::found(open));
        }
        let words = if pr["reviewDecision"] == "APPROVED" {
            "Approved"
        } else {
            "Reviewed"
        };
        Some(Outcome {
            tone: CardTone::Green,
            words: words.to_string(),
        })
    }

    fn stage(&self, queued: Option<&QueuedLine>) -> ReviewStage {
        let pr = self.pr;
        let tag = text(&pr["tag"]["words"]);
        if self.runs.shown || matches!(tag, "Reviewing" | "Asks you") {
            return Stage::live();
        }
        if queued.is_some() || tag == "Queued" {
            return Stage::active(StageAt::Queued, "Approved", CardTone::Amber);
        }
        let dropped = !text(&pr["approvalDropped"]).is_empty();
        if !dropped && (self.band == "approved" || tag == "Approved") {
            return Stage::done();
        }
        if !dropped && tag == "Ready to approve" {
            return Stage::active(StageAt::Verdict, "Approved", CardTone::Green);
        }
        let changes_asked = dropped
            || tag == "Changes asked"
            || pr["reviewDecision"] == "CHANGES_REQUESTED"
            || self
                .result()
                .is_some_and(|outcome| outcome.tone != CardTone::Green);
        if changes_asked {
            return Stage::active(StageAt::Verdict, "Changes asked", CardTone::Red);
        }
        if matches!(tag, "Ready" | "All handled" | "Nothing found") || self.approve().is_some() {
            return Stage::active(StageAt::Verdict, "Approved", CardTone::Green);
        }
        if matches!(tag, "New commits" | "Asked again" | "Stopped") {
            return Stage::active(StageAt::Review, "Approved", CardTone::Amber);
        }
        Stage::active(StageAt::Queued, "Approved", CardTone::Amber)
    }

    fn line(&self) -> Vec<Said> {
        if !self.has_line() || self.runs.shown {
            return Vec::new();
        }
        let pr = self.pr;
        let only = (pr["level"] == "comments")
            .then(|| item("comments only", CardTone::Muted, self.level_tip()));
        let Some(result) = self.result() else {
            let said = item("Not reviewed yet", CardTone::Muted, "");
            return only.map(|only| vec![said, only]).unwrap_or_default();
        };
        let past = &pr["past"];
        let done = &past["reviewed"];
        let head: String = text(first([&done["head"], &past["head"], &pr["head"]]))
            .chars()
            .take(7)
            .collect();
        let at = said(first([&done["endedAt"], &past["at"]]), self.now);
        let words = capital(&result.words);
        let parts = [
            Some(item(words, result.tone, "")),
            only,
            (!head.is_empty()).then(|| item(head, CardTone::Muted, "")),
            (!at.is_empty()).then(|| item(at, CardTone::Muted, "")),
            Self::brief(done).map(|brief| item(brief, CardTone::Muted, "")),
        ];
        parts.into_iter().flatten().collect()
    }

    fn brief(done: &Value) -> Option<String> {
        let steps = list(&done["steps"]);
        if steps.is_empty() {
            return None;
        }
        let at = |key: &str| clock::parse(text(&done[key]));
        let took = at("endedAt")
            .zip(at("startedAt"))
            .map(|(end, start)| end - start)
            .filter(|took| *took >= 0);
        let finished = steps.iter().filter(|step| step["state"] == "done").count();
        let actions: i64 = steps
            .iter()
            .map(|step| step["actions"].as_i64().unwrap_or(0))
            .sum();
        let counted = |n: usize, one: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            many => Some(format!("{many} {one}s")),
        };
        let said = [
            took.map(clock::span),
            counted(finished, "step"),
            counted(usize::try_from(actions).unwrap_or_default(), "action"),
        ];
        let said = said.into_iter().flatten().collect::<Vec<_>>().join(", ");
        (!said.is_empty()).then_some(said)
    }

    fn facts(&self, by_line: bool) -> Vec<Said> {
        let (pr, now) = (self.pr, self.now);
        let (background, past) = (&pr["background"], &pr["past"]);
        if truthy(background) {
            let what = if truthy(&background["asking"]) {
                "open the terminal to answer".to_string()
            } else {
                String::new()
            };
            let model = text(&background["model"]);
            let both = self.header.providers.both;
            return [
                (!what.is_empty()).then(|| item(what, CardTone::Muted, self.tip_of(background))),
                (!model.is_empty()).then(|| item(model, CardTone::Muted, MODEL_TIP)),
            ]
            .into_iter()
            .flatten()
            .chain(provider_items(both, background))
            .chain(self.claim())
            .collect();
        }
        if !truthy(past) {
            return Vec::new();
        }
        let ago = said(&past["at"], now);
        let before = if truthy(&past["head"]) {
            format!("review of {} · ", text(&past["head"]))
        } else {
            String::new()
        };
        let why = text(&past["why"]);
        let both = self.header.providers.both;
        [
            (!by_line).then(|| item(format!("{before}{ago}"), CardTone::Muted, "")),
            (truthy(&past["ended"]) && !truthy(&past["open"]))
                .then(|| item(text(&past["ended"]), CardTone::Muted, "")),
        ]
        .into_iter()
        .flatten()
        .chain(provider_items(both, past))
        .chain((!why.is_empty()).then(|| {
            item(
                format!("Nothing to reopen: {why}"),
                CardTone::Muted,
                NOTHING,
            )
        }))
        .collect()
    }

    fn tip_of(&self, background: &Value) -> String {
        let attach = format!("{} in a terminal opens it", text(&background["attach"]));
        match (
            background["phase"] == "reviewing",
            truthy(&background["endsAt"]),
        ) {
            (true, true) => format!(
                "{attach}; stopped at {} if still running",
                said(&background["endsAt"], self.now)
            ),
            _ => attach,
        }
    }

    fn claim(&self) -> Option<Said> {
        let claim = &self.pr["claim"];
        let session = text(&claim["session"]);
        (!session.is_empty()).then(|| {
            let id: String = session.chars().take(8).collect();
            let tip = format!(
                "Session {session} claimed this pass at {}",
                said(&claim["at"], self.now)
            );
            item(format!("by session {id}"), CardTone::Muted, tip)
        })
    }

    fn session(&self) -> Vec<Said> {
        if self.runs.shown {
            Vec::new()
        } else {
            self.facts(self.has_line())
        }
    }

    fn gone(&self) -> String {
        match text(&self.pr["approvalDropped"]) {
            head if head.is_empty() || self.runs.shown => String::new(),
            head => {
                format!("Your approval of {head} was dropped by this review: its findings stand")
            }
        }
    }

    fn approve(&self) -> Option<Approve> {
        let pr = self.pr;
        let head = text(&pr["head"]);
        let tag = text(&pr["tag"]["words"]);
        let (words, tip) = if tag == "Ready to approve" {
            let tip = format!("Post your approval of {head}, the head its review found nothing outstanding in. A new push takes this away.");
            ("Approve", tip)
        } else if truthy(&pr["approvalDropped"]) && !matches!(tag, "Reviewing" | "Asks you") {
            let tip = format!("Post your approval of {head} again, over the findings that stand. A new push takes this away.");
            ("Approve again", tip)
        } else {
            return None;
        };
        Some(Approve {
            words: words.into(),
            tip,
            head: head.into(),
        })
    }

    fn did(&self) -> Option<DidPanel> {
        let (pr, key) = (
            self.pr,
            format!("{}#{}", text(&self.pr["repo"]), self.pr["number"]),
        );
        if self.runs.shown {
            let progress = &pr["background"]["progress"];
            let lock = &pr["lock"];
            let from = if list(&progress["steps"]).is_empty() {
                lock
            } else {
                progress
            };
            if list(&from["steps"]).is_empty() {
                return None;
            }
            return Some(Did::of_parts(key, true, from, None, self.now));
        }
        let done = &pr["past"]["reviewed"];
        let result = self.result()?;
        if list(&done["steps"]).is_empty() {
            return None;
        }
        let result = DidResult {
            tone: result.tone.as_str().to_string(),
            words: result.words,
        };
        Some(Did::of_parts(key, false, done, Some(result), self.now))
    }

    fn run(&self) -> Option<CardRun> {
        if !self.runs.shown {
            return None;
        }
        let pr = self.pr;
        let actions = pr["lock"]["actions"].as_i64().map(|actions| {
            let plural = if actions == 1 { "" } else { "s" };
            item(format!("{actions} action{plural}"), CardTone::Muted, "")
        });
        let claim = (!truthy(&pr["background"])).then(|| self.claim()).flatten();
        let meta: Vec<Said> = actions
            .into_iter()
            .chain(claim)
            .chain(self.facts(false))
            .collect();
        let steps = ReviewRun::steps(pr, self.now);
        if meta.is_empty() && steps.is_empty() {
            return None;
        }
        Some(CardRun {
            meta,
            run: Run {
                steps,
                presses: ReviewRun::presses(pr, false),
                session: ReviewRun::session(pr),
            },
        })
    }
}

fn provider_items(both: bool, holder: &Value) -> Vec<Said> {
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
                Some(item(
                    name,
                    CardTone::Muted,
                    if why.is_empty() { name } else { why },
                ))
            })
            .collect();
    }
    let name = text(&holder["cliName"]);
    if name.is_empty() {
        return Vec::new();
    }
    let why = text(&holder["cliWhy"]);
    vec![item(
        name,
        CardTone::Muted,
        if why.is_empty() { name } else { why },
    )]
}

fn first<const N: usize>(keys: [&Value; N]) -> &Value {
    keys.into_iter()
        .find(|key| truthy(key))
        .unwrap_or(&Value::Null)
}

#[cfg(test)]
#[path = "tests/reviewcard.rs"]
mod tests;
