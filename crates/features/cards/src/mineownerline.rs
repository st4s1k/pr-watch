use crate::cardthread::{TellKind, TellState, ThreadOwner, ThreadOwnerKind};
use prw_answers::foldopens::{FoldOwnerLine, OwnerAct, OwnerPiece};
use prw_types::clock;

use crate::mineentry::{said_str, seconds_since_str, span, Entry};
use crate::owncard::OwnCard;

const ACTS: [(ThreadOwnerKind, &str, &str); 2] = [
    (
        ThreadOwnerKind::Approval,
        "Open terminal",
        "Its window here: answer what it asks",
    ),
    (
        ThreadOwnerKind::Stuck,
        "Open its window",
        "Its window here: see why it does not answer",
    ),
];

pub(crate) struct OwnerLine<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> OwnerLine<'a> {
    pub(crate) fn of(pr: &'a OwnCard, now: i64) -> OwnerLine<'a> {
        OwnerLine { pr: Entry(pr), now }
    }

    fn tell(&self) -> Option<&'a TellState> {
        self.pr.0.thread.as_ref().and_then(|t| t.tell.as_ref())
    }

    fn nudged(&self, owner: &ThreadOwner) -> String {
        match owner.nudged.as_deref().filter(|at| !at.is_empty()) {
            Some(at) => format!(" · nudged at {}", said_str(Some(at), self.now)),
            None => String::new(),
        }
    }

    fn words(&self, owner: &ThreadOwner) -> Option<(Vec<OwnerPiece>, &'static str)> {
        let who = owner.who.as_str();
        let text_of = |words: String| OwnerPiece::Text { text: words };
        let session_of = |who: &str| OwnerPiece::Session {
            text: who.to_string(),
        };
        Some(match owner.kind {
            ThreadOwnerKind::Sent => (
                vec![
                    text_of("Sent to ".into()),
                    session_of(who),
                    text_of(format!(" at {}", said_str(owner.at.as_deref(), self.now))),
                ],
                "",
            ),
            ThreadOwnerKind::Idle => (
                vec![
                    session_of(who),
                    text_of(" is idle · ".into()),
                    OwnerPiece::Tick {
                        text: span(owner.since.as_deref().unwrap_or(""), self.now),
                    },
                ],
                "amber",
            ),
            ThreadOwnerKind::OnIt => (
                vec![
                    session_of(who),
                    text_of(" is on it · ".into()),
                    OwnerPiece::Tick {
                        text: span(owner.since.as_deref().unwrap_or(""), self.now),
                    },
                ],
                "",
            ),
            ThreadOwnerKind::Approval => (
                vec![text_of("Waits for your approval in its window".into())],
                "amber",
            ),
            ThreadOwnerKind::Stuck => {
                let mut pieces = vec![
                    session_of(who),
                    text_of(format!(" has not answered{}", self.nudged(owner))),
                ];
                if let Some(secs) = seconds_since_str(owner.since.as_deref(), self.now) {
                    pieces.insert(0, text_of(format!("Stuck {}: ", clock::minute_span(secs))));
                }
                (pieces, "red")
            }
            ThreadOwnerKind::Waits => (vec![text_of("Waits for a session".into())], ""),
            ThreadOwnerKind::Holds => return None,
        })
    }

    fn started(&self) -> bool {
        self.tell()
            .is_some_and(|tell| tell.state == TellKind::Started || tell.ours)
    }

    pub(crate) fn build(&self, id: &str) -> Option<FoldOwnerLine> {
        if id.is_empty() {
            return None;
        }
        let owner = self.pr.thread.as_ref()?.owners.get(id)?;
        let (pieces, tone) = self.words(owner)?;
        let moves = ACTS
            .iter()
            .filter(|(kind, _, _)| owner.acts == Some(*kind) && self.started());
        let acts: Vec<OwnerAct> = moves
            .map(|(_, said, title)| OwnerAct {
                action: "term".to_string(),
                text: (*said).to_string(),
                title: (*title).to_string(),
                ids: owner.ids.join(","),
            })
            .collect();
        Some(FoldOwnerLine {
            pieces,
            tone: tone.to_string(),
            since: owner.since.clone(),
            acts,
        })
    }
}
