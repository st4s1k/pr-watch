// The worlds of the My PRs card's own controls: the plain band with its first card changed where a control needs a state the file
// does not hold (a finding with its mark box, a failing check that can run again, a conflict, a wait, a teammate's comment, a
// session to tell). `prw` gives these in its words; the test gives the same words in the shape `prw` gives them.
use crate::common::fixed::*;
use crate::worlds::Worlds;
use prw_window::did::DidPanel;
use prw_window::myprs::{Card, FoldRow, Go, Tell, TellMove, TicketStop};
use serde_json::{json, Value};

/// The marks a finding or a comment lists, as `prw` gives them in one string.
const MARKS: &str = r#"[{"value":"","label":"Open"},{"value":"done","label":"Done"},{"value":"not relevant","label":"Not relevant"},{"value":"left as is","label":"Left as is"}]"#;

/// The pass a card's What it did opens, as `prw` words it.
fn panel() -> DidPanel {
    let world: Value = serde_json::from_str(DID_RUN_WORLD).expect("a valid run world");
    serde_json::from_value(world["panel"].clone()).expect("a pass's panel")
}

impl Worlds {
    /// My PRs whose first card is changed by `patch`.
    pub fn mine(patch: impl FnOnce(&mut Card)) -> Fixed {
        let mut world = Self::my_prs();
        patch(&mut world.band.cards[0]);
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// The first card offers `word` as its review button, in `words`.
    pub fn going(word: &str, words: &str) -> Fixed {
        Self::mine(|card| {
            card.go = Some(Go {
                word: word.into(),
                words: words.into(),
                tip: "A full private review of this PR now".into(),
                off: false,
            });
        })
    }

    /// The first card's first finding opens to a body with Send to my session and a mark box.
    pub fn finding_marked() -> Fixed {
        Self::mine(|card| {
            let opens = &mut card.fold.as_mut().expect("a fold").rows[0].opens;
            opens["id"] = json!("f1");
            opens["send"] = json!(true);
            opens["mark"] = json!({"choices": MARKS, "label": "Open", "value": ""});
        })
    }

    /// The first card has an open finding not told yet, so Send all shows.
    pub fn sending_all() -> Fixed {
        Self::mine(|card| card.send_all = true)
    }

    /// The first card has a session told, with these moves (`do`, words) and files an earlier session left.
    pub fn telling(moves: &[(&str, &str)], leftovers: &[&str]) -> Fixed {
        let moves = moves.to_vec();
        Self::mine(|card| {
            card.tell = Some(Tell {
                name: "API-12-api-fix".into(),
                session: "s12".into(),
                moves: moves
                    .iter()
                    .map(|(word, words)| TellMove {
                        word: (*word).into(),
                        words: (*words).into(),
                        tip: String::new(),
                    })
                    .collect(),
                leftovers: leftovers.iter().map(|file| (*file).into()).collect(),
            });
        })
    }

    /// The first card has a row of this kind in its fold, open to `opens`.
    pub fn with_row(id: &str, kind: &str, title: &str, opens: Value) -> Fixed {
        let (id, kind, title) = (id.to_string(), kind.to_string(), title.to_string());
        Self::mine(move |card| {
            let row: FoldRow = serde_json::from_value(json!({
                "id": id, "kind": kind, "mark": "act", "title": title, "body": true, "open": false,
                "part": format!("row {id}"), "owner": {"kind": "plain", "name": "", "said": ""},
                "opens": opens,
            }))
            .expect("a fold row");
            card.fold.as_mut().expect("a fold").rows.push(row);
        })
    }

    /// A card behind main with Solve and Rebase now.
    pub fn behind() -> Fixed {
        Self::with_row(
            "behind-1",
            "behind",
            "Behind main",
            json!({
                "kind": "behind", "what": "Behind main", "tail": ": 3 commits of main are not in this branch.",
                "quiet": false, "solve": {"state": "button", "who": "", "at": ""},
                "now": {"state": "button", "disabled": false,
                    "title": "Rebase the branch on main and push it, now (asks first): CI reruns, approvals may drop"},
            }),
        )
    }

    /// Two cards behind main: Rebase all behind shows over the list.
    pub fn behind_all() -> Fixed {
        let mut world = Self::my_prs();
        world.band.rebase_all = vec!["api#221".into(), "api#214".into()];
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// A failing check that can run again.
    pub fn failing_check() -> Fixed {
        Self::with_row(
            "check:test",
            "check",
            "test",
            json!({
                "kind": "check", "name": "test", "required": true, "url": "https://github.example/runs/1", "at": "11:02",
                "rerun": {"state": "button", "started": ""},
            }),
        )
    }

    /// A PR kept after one that closed unmerged, and the mark of someone it waits for.
    pub fn waiting() -> Fixed {
        Self::with_row(
            "wait-1",
            "wait",
            "Waits for Lena",
            json!({
                "kind": "wait", "key": "api#221", "after": {"pr": "api #220"},
                "mark": {"yours": false, "ticket": "API-12", "who": "Lena", "what": "which markets count as void?",
                    "link": null, "by": "API-12 and the PRs on it \u{b7} set by you, 11:40"},
            }),
        )
    }

    /// The first card can set a wait on its ticket.
    pub fn waitable() -> Fixed {
        Self::mine(|card| card.wait_ticket = "API-12".into())
    }

    /// A teammate's comment with its mark box and the reply your session drafted, ready to post.
    pub fn commented() -> Fixed {
        Self::with_row(
            "t1",
            "comment",
            "Lena: run it in the transaction",
            json!({
                "kind": "comment", "id": "PRRT_1", "first": null, "thread": null,
                "place": {"text": "src/upload.rs:42", "url": "https://github.example/acme/api/pull/221#discussion_r1"},
                "mark": {"choices": MARKS, "label": "Open", "value": ""},
                "draft": {"head": "reply to post", "text": "Good catch: the save is inside the transaction now.",
                    "post": {"thread": "PRRT_1", "title": "Posts this reply on GitHub in your name, in this comment's thread"}},
            }),
        )
    }

    /// The first card has a ticket whose session can be stopped.
    pub fn stoppable() -> Fixed {
        Self::mine(|card| {
            card.ticket_stop = Some(TicketStop {
                key: "API-12".into(),
                version: "1.4".into(),
            });
        })
    }

    /// The first card's review has a finished pass kept, so What it did shows.
    pub fn reviewed() -> Fixed {
        Self::mine(|card| card.did = Some(panel()))
    }
}
