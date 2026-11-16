//! The line under an open item of a My PRs card that says who is on it and since when: "API-12 is on it · 3 min",
//! "Sent to API-12 at 14:52", "Waits for a session"; amber when the session said not mine or waits for your approval
//! in its window, red when stuck. Worked out as data (its pieces, tone, clock and moves); the template
//! (`mine_body.html`) writes it out and draws the moves only for a page on the Mac. A session in a piece is drawn as
//! its link. The words are the page's `ownerUi.line` ones.
use serde_json::{json, Value};

use crate::mineentry::{list, said, span, text, truthy, Entry};

/// The moves under the first item of a kind: its kind, the button's words and its tooltip.
const ACTS: [(&str, &str, &str); 2] = [
    (
        "approval",
        "Open terminal",
        "Its window here: answer what it asks",
    ),
    (
        "stuck",
        "Open its window",
        "Its window here: see why it does not answer",
    ),
];
/// Where a stuck item's session can be switched.
const WHERE_STUCK: &str = "switch the session above";

pub(crate) struct OwnerLine<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> OwnerLine<'a> {
    pub(crate) fn of(pr: &'a Value, now: i64) -> OwnerLine<'a> {
        OwnerLine { pr: Entry(pr), now }
    }

    fn tell(&self) -> &'a Value {
        &self.pr.0["thread"]["tell"]
    }

    /// The minutes since a stamp, rounded, as the page said "Stuck 22 min".
    fn minutes(&self, since: &Value) -> i64 {
        let at = since.as_str().and_then(prw_core::clock::parse);
        ((self.now - at.unwrap_or(0)).max(0) as f64 / 60.0).round() as i64
    }

    fn nudged(&self, owner: &Value) -> String {
        match truthy(&owner["nudged"]) {
            true => format!(" · nudged at {}", said(&owner["nudged"], self.now)),
            false => String::new(),
        }
    }

    /// An owner's pieces and tone by its kind; none for a kind the card has no words for.
    fn words(&self, owner: &Value) -> Option<(Vec<Value>, &'static str)> {
        let who = text(&owner["who"]);
        let (text_of, session_of) = (
            |words: String| json!({"kind": "text", "text": words}),
            |who: &str| json!({"kind": "session", "text": who}),
        );
        let at = || said(&owner["at"], self.now);
        let stuck = || format!("Stuck {} min: ", self.minutes(&owner["since"]));
        Some(match text(&owner["kind"]) {
            "sent" => (
                vec![
                    text_of("Sent to ".into()),
                    session_of(who),
                    text_of(format!(" at {}", at())),
                ],
                "",
            ),
            "idle" => (
                vec![
                    session_of(who),
                    text_of(" is idle · ".into()),
                    json!({"kind": "tick", "text": span(text(&owner["since"]), self.now)}),
                ],
                "amber",
            ),
            "on it" => (
                vec![
                    session_of(who),
                    text_of(" is on it · ".into()),
                    json!({"kind": "tick", "text": span(text(&owner["since"]), self.now)}),
                ],
                "",
            ),
            "not mine" => {
                let why = match (truthy(&owner["acts"]) || truthy(&owner["comment"]))
                    && truthy(&owner["why"])
                {
                    true => format!(": \"{}\"", text(&owner["why"])),
                    false => String::new(),
                };
                (
                    vec![
                        session_of(who),
                        text_of(format!(" says not mine, {}{why}", at())),
                    ],
                    "amber",
                )
            }
            "approval" => (
                vec![text_of("Waits for your approval in its window".into())],
                "amber",
            ),
            "stuck" => (
                vec![
                    text_of(stuck()),
                    session_of(who),
                    text_of(format!(" has not answered{}", self.nudged(owner))),
                ],
                "red",
            ),
            "review stuck" => (
                vec![text_of(format!(
                    "{}the review has not answered{}",
                    stuck(),
                    self.nudged(owner)
                ))],
                "red",
            ),
            "waits" => (vec![text_of("Waits for a session".into())], ""),
            _ => return None,
        })
    }

    /// A window PR Watch started: it can be opened here.
    fn started(&self) -> bool {
        let tell = self.tell();
        tell["state"] == "started" || truthy(&tell["ours"])
    }

    /// The sessions an item may go to besides the one told: its name menu.
    fn switchable(&self) -> bool {
        let tell = self.tell();
        list(&tell["menu"])
            .iter()
            .any(|one| truthy(&one["session"]) && one["session"] != tell["session"])
    }

    /// The line of the owner of item `id` (a finding's id, a comment's label), null with nobody on it. `where` and
    /// `acts` are the moves of a page on the Mac.
    pub(crate) fn json(&self, id: &str) -> Value {
        let owner = &self.pr["thread"]["owners"][id];
        if id.is_empty() || !truthy(owner) {
            return Value::Null;
        }
        let Some((pieces, tone)) = self.words(owner) else {
            return Value::Null;
        };
        let act = text(&owner["acts"]);
        let place = match act == "stuck" && self.switchable() {
            true => WHERE_STUCK,
            false => "",
        };
        let ids: Vec<&str> = list(&owner["ids"]).iter().map(text).collect();
        let moves = ACTS
            .iter()
            .filter(|(kind, _, _)| *kind == act && self.started());
        let acts: Vec<Value> = moves
            .map(|(_, said, title)| json!({"do": "term", "text": said, "title": title, "ids": ids.join(",")}))
            .collect();
        json!({"pieces": pieces, "tone": tone, "since": owner["since"], "where": place, "acts": acts})
    }
}
