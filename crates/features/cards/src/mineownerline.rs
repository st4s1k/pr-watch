use prw_types::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, said, seconds_since, span, text, truthy, Entry};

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

    fn nudged(&self, owner: &Value) -> String {
        if truthy(&owner["nudged"]) {
            format!(" · nudged at {}", said(&owner["nudged"], self.now))
        } else {
            String::new()
        }
    }

    fn words(&self, owner: &Value) -> Option<(Vec<Value>, &'static str)> {
        let who = text(&owner["who"]);
        let (text_of, session_of) = (
            |words: String| json!({"kind": "text", "text": words}),
            |who: &str| json!({"kind": "session", "text": who}),
        );
        let at = || said(&owner["at"], self.now);
        let stuck = || {
            seconds_since(&owner["since"], self.now)
                .map(|secs| format!("Stuck {}: ", clock::minute_span(secs)))
        };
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
                let why = if (truthy(&owner["acts"]) || truthy(&owner["comment"]))
                    && truthy(&owner["why"])
                {
                    format!(": \"{}\"", text(&owner["why"]))
                } else {
                    String::new()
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
            "stuck" => {
                let mut pieces = vec![
                    session_of(who),
                    text_of(format!(" has not answered{}", self.nudged(owner))),
                ];
                if let Some(minutes) = stuck() {
                    pieces.insert(0, text_of(minutes));
                }
                (pieces, "red")
            }
            "review stuck" => (
                vec![text_of(match stuck() {
                    Some(minutes) => {
                        format!("{minutes}the review has not answered{}", self.nudged(owner))
                    }
                    None => format!("The review has not answered{}", self.nudged(owner)),
                })],
                "red",
            ),
            "waits" => (vec![text_of("Waits for a session".into())], ""),
            _ => return None,
        })
    }

    fn started(&self) -> bool {
        let tell = self.tell();
        tell["state"] == "started" || truthy(&tell["ours"])
    }

    pub(crate) fn json(&self, id: &str) -> Value {
        let owner = &self.pr["thread"]["owners"][id];
        if id.is_empty() || !truthy(owner) {
            return Value::Null;
        }
        let Some((pieces, tone)) = self.words(owner) else {
            return Value::Null;
        };
        let act = text(&owner["acts"]);
        let ids: Vec<&str> = list(&owner["ids"]).iter().map(text).collect();
        let moves = ACTS
            .iter()
            .filter(|(kind, _, _)| *kind == act && self.started());
        let acts: Vec<Value> = moves
            .map(|(_, said, title)| json!({"do": "term", "text": said, "title": title, "ids": ids.join(",")}))
            .collect();
        json!({"pieces": pieces, "tone": tone, "since": owner["since"], "acts": acts})
    }
}
