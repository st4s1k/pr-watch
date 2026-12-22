use prw_answers::foldopens::{FoldOwnerLine, OwnerAct, OwnerPiece};
use prw_types::clock;
use serde_json::Value;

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

    fn words(&self, owner: &Value) -> Option<(Vec<OwnerPiece>, &'static str)> {
        let who = text(&owner["who"]);
        let text_of = |words: String| OwnerPiece::Text { text: words };
        let session_of = |who: &str| OwnerPiece::Session {
            text: who.to_string(),
        };
        Some(match text(&owner["kind"]) {
            "sent" => (
                vec![
                    text_of("Sent to ".into()),
                    session_of(who),
                    text_of(format!(" at {}", said(&owner["at"], self.now))),
                ],
                "",
            ),
            "idle" => (
                vec![
                    session_of(who),
                    text_of(" is idle · ".into()),
                    OwnerPiece::Tick {
                        text: span(text(&owner["since"]), self.now),
                    },
                ],
                "amber",
            ),
            "on it" => (
                vec![
                    session_of(who),
                    text_of(" is on it · ".into()),
                    OwnerPiece::Tick {
                        text: span(text(&owner["since"]), self.now),
                    },
                ],
                "",
            ),
            "approval" => (
                vec![text_of("Waits for your approval in its window".into())],
                "amber",
            ),
            "stuck" => {
                let mut pieces = vec![
                    session_of(who),
                    text_of(format!(" has not answered{}", self.nudged(owner))),
                ];
                if let Some(secs) = seconds_since(&owner["since"], self.now) {
                    pieces.insert(0, text_of(format!("Stuck {}: ", clock::minute_span(secs))));
                }
                (pieces, "red")
            }
            "waits" => (vec![text_of("Waits for a session".into())], ""),
            _ => return None,
        })
    }

    fn started(&self) -> bool {
        let tell = self.tell();
        tell["state"] == "started" || truthy(&tell["ours"])
    }

    pub(crate) fn build(&self, id: &str) -> Option<FoldOwnerLine> {
        let owner = &self.pr["thread"]["owners"][id];
        if id.is_empty() || !truthy(owner) {
            return None;
        }
        let (pieces, tone) = self.words(owner)?;
        let act = text(&owner["acts"]);
        let ids: Vec<&str> = list(&owner["ids"]).iter().map(text).collect();
        let moves = ACTS
            .iter()
            .filter(|(kind, _, _)| *kind == act && self.started());
        let acts: Vec<OwnerAct> = moves
            .map(|(_, said, title)| OwnerAct {
                action: "term".to_string(),
                text: (*said).to_string(),
                title: (*title).to_string(),
                ids: ids.join(","),
            })
            .collect();
        Some(FoldOwnerLine {
            pieces,
            tone: tone.to_string(),
            since: owner["since"].as_str().map(str::to_string),
            acts,
        })
    }
}
