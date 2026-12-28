use super::worlds::Worlds;
use crate::common::fixed::*;
use crate::common::watching::part;
use prw_window::autoreview::AutoReviewLine;
use prw_window::did::DidPanel;
use prw_window::history::{HistoryAnswer, HistoryPr, HistorySprint, HistoryStory, HistoryTicket};
use prw_window::myprs::{
    Card, CardColour, FoldRow, Go, StoppedInfo, Tell, TellMove, TicketClaim, TicketStop,
};
use serde_json::{json, Value};

fn marks() -> Value {
    json!([
        {"value": "", "label": "Open"},
        {"value": "done", "label": "Done"},
        {"value": "not relevant", "label": "Not relevant"},
        {"value": "left as is", "label": "Left as is"},
    ])
}

fn panel() -> DidPanel {
    let world: Value = serde_json::from_str(DID_RUN_WORLD).expect("a valid run world");
    serde_json::from_value(world["panel"].clone()).expect("a pass's panel")
}

impl Worlds {
    pub fn mine(patch: impl FnOnce(&mut Card)) -> Fixed {
        let mut world = Self::my_prs();
        patch(&mut world.band.cards[0]);
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    pub fn going(word: &str, words: &str) -> Fixed {
        Self::mine(|card| {
            card.go = Some(Go {
                word: word.into(),
                words: words.into(),
                tip: "A full private review of this PR now".into(),
                off: false,
                asks: false,
                ask_for: prw_types::AskFor::Full,
            });
        })
    }

    pub fn asking_mine() -> Fixed {
        Self::mine(|card| {
            card.auto_review = Some(AutoReviewLine {
                on: false,
                words: "From the repo rule".into(),
            });
            card.go = Some(Go {
                word: "review-mine".into(),
                words: "Review now".into(),
                tip: "A full private review of this PR now".into(),
                off: false,
                asks: true,
                ask_for: prw_types::AskFor::Full,
            });
        })
    }

    pub fn reviewers_asked() -> Fixed {
        Self::mine(|card| {
            card.reviewers = part(json!({
                "people": [{"login": "mira-k", "approved": false}],
                "off": [{"login": "dan", "at": "13:20"}],
            }));
        })
    }

    pub fn live_fix() -> Fixed {
        Self::mine(|card| {
            card.steps[1] = prw_window::myprs::CardStep {
                name: "Fix".into(),
                state: "run".into(),
                word: "running".into(),
                fact: "on it · 6 min".into(),
                lead: "on it · ".into(),
                clock: "6 min".into(),
                since: String::new(),
                life: "active".into(),
                doing: "Running the upload tests".into(),
                doing_since: String::new(),
                doing_clock: "40 s".into(),
                said: "The retry cap holds on 504 now; next I check that the…".into(),
                session: "API-12-api-221-fix".into(),
                session_name: "Fixing".into(),
                url: String::new(),
                label: String::new(),
            };
        })
    }

    pub fn nobody_asked() -> Fixed {
        Self::mine(|card| {
            card.reviewers = part(json!({
                "default": {"group": "team-api", "count": 3},
            }));
        })
    }

    pub fn finding_marked() -> Fixed {
        Self::mine(|card| {
            if let Some(prw_window::myprs::FoldOpens::Finding(finding)) =
                &mut card.fold.as_mut().expect("a fold").rows[0].opens
            {
                finding.id = "f1".into();
                finding.send = true;
                finding.mark = Some(
                    serde_json::from_value(
                        json!({"choices": marks(), "label": "Open", "value": ""}),
                    )
                    .unwrap(),
                );
            }
        })
    }

    pub fn handed_change() -> Fixed {
        Self::with_row(
            "h1",
            "change",
            "Use the new name",
            json!({"kind": "change", "id": "h1", "markDone": true, "said": "Use the new name", "by": "API-12", "at": "11:05"}),
        )
    }

    pub fn sending_all() -> Fixed {
        Self::mine(|card| card.send_all = true)
    }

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

    pub fn behind_all() -> Fixed {
        let mut world = Self::my_prs();
        world.band.rebase_all = vec!["api#221".into(), "api#214".into()];
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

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

    pub fn waiting() -> Fixed {
        Self::with_row(
            "wait-1",
            "wait",
            "Waits for Lena",
            json!({
                "kind": "wait", "key": "api#221", "after": {"pr": "api #220"},
                "mark": {"yours": false, "ticket": "API-12", "who": "Lena", "what": "which orders count as gifts?",
                    "link": null, "by": "API-12 and the PRs on it \u{b7} set by you, 11:40"},
            }),
        )
    }

    pub fn conditioned() -> Fixed {
        Self::with_row(
            "wait-1",
            "wait",
            "Your go \u{b7} 1 of 2 met",
            json!({
                "kind": "wait", "key": "api#221", "after": null,
                "mark": {"yours": true, "ticket": "API-12", "who": "you", "what": "Hold until the columns are filled.",
                    "link": null, "by": "API-12 and the PRs on it \u{b7} set by you, 11:40", "met": 1, "of": 2,
                    "conditions": [
                        {"text": "Columns filled", "status": "you check", "names": [], "pr": null,
                            "check": {"kind": "command", "text": "select count(*) from cols where filled is null"}},
                        {"text": "Fix for the job failure merged", "status": "met", "check": null, "names": [],
                            "pr": {"key": "app#197", "state": "merged", "mine": false, "url": "https://github.example/acme/app/pull/197"}},
                    ]},
            }),
        )
    }

    pub fn waitable() -> Fixed {
        Self::mine(|card| card.wait_ticket = "API-12".into())
    }

    pub fn commented() -> Fixed {
        Self::with_row(
            "t1",
            "comment",
            "Lena: run it in the transaction",
            json!({
                "kind": "comment", "id": "PRRT_1", "first": null, "thread": null,
                "place": {"text": "src/upload.rs:42", "url": "https://github.example/acme/api/pull/221#discussion_r1"},
                "mark": {"choices": marks(), "label": "Open", "value": ""},
                "draft": {"head": "reply to post", "text": "Good catch: the save is inside the transaction now.",
                    "post": {"thread": "PRRT_1", "title": "Posts this reply on GitHub in your name, in this comment's thread"}},
            }),
        )
    }

    pub fn stoppable() -> Fixed {
        Self::mine(|card| {
            card.ticket_stop = Some(TicketStop {
                key: "API-12".into(),
                version: Some(prw_types::StateVersion::new(14)),
            });
        })
    }

    pub fn claimed() -> Fixed {
        Self::mine(|card| {
            card.ticket_claim = Some(TicketClaim {
                key: "API-12".into(),
                name: "ORD-734-orders".into(),
                line: "Claimed by ORD-734-orders · idle since 01:22".into(),
                closed: "claimed by ORD-734-orders".into(),
                hover: "Claimed by ORD-734-orders. Claim hands it to PR Watch.".into(),
            });
            card.go = Some(Go {
                word: "review-mine".into(),
                words: "Review now".into(),
                tip: "Claimed by ORD-734-orders. Claim hands it to PR Watch.".into(),
                off: true,
                asks: false,
                ask_for: prw_types::AskFor::Full,
            });
        })
    }

    pub fn reviewed() -> Fixed {
        Self::mine(|card| card.did = Some(panel()))
    }

    pub fn stopped_pr() -> Fixed {
        Self::mine(|card| {
            card.colour = CardColour::Amber;
            card.word = "Stopped by you".into();
            card.tip = None;
            card.go = None;
            card.stopped = Some(StoppedInfo {
                left: "Fixing".into(),
                stays: "Its staged and unsaved files stay in your checkout.".into(),
                gated: false,
            });
        })
    }

    pub fn history() -> Fixed {
        let mut fixed = Self::prs();
        fixed.history = Some(HistoryAnswer {
            searched: true,
            count: 3,
            sprints: vec![
                HistorySprint {
                    id: "23".into(),
                    name: "Sprint 23".into(),
                    active: true,
                    when: "ends Wed 25 Nov".into(),
                    count: 2,
                    stories: vec![HistoryStory {
                        key: "KIT-140".into(),
                        title: "Export job retries".into(),
                        url: "https://jira.example/browse/KIT-140".into(),
                        count: 1,
                        tickets: vec![HistoryTicket {
                            key: "KIT-143".into(),
                            title: "Retry header on export calls".into(),
                            url: "https://jira.example/browse/KIT-143".into(),
                            prs: vec![HistoryPr {
                                key: "acme/harbor#214".into(),
                                title: "Add retry header to export calls".into(),
                                state: "merged".into(),
                                day: "16 Nov".into(),
                                place: "harbor #214".into(),
                                url: "https://github.com/acme/harbor/pull/214".into(),
                            }],
                        }],
                    }],
                    tickets: vec![HistoryTicket {
                        key: "KIT-151".into(),
                        title: "Round the quote to cents".into(),
                        url: "https://jira.example/browse/KIT-151".into(),
                        prs: vec![HistoryPr {
                            key: "acme/lantern#58".into(),
                            title: "Round quote to cents".into(),
                            state: "merged".into(),
                            day: "13 Nov".into(),
                            place: "lantern #58".into(),
                            url: "https://github.com/acme/lantern/pull/58".into(),
                        }],
                    }],
                    prs: Vec::new(),
                },
                HistorySprint {
                    id: "22".into(),
                    name: "Sprint 22".into(),
                    active: false,
                    when: "ended Wed 11 Nov".into(),
                    count: 1,
                    stories: Vec::new(),
                    tickets: vec![HistoryTicket {
                        key: "KIT-132".into(),
                        title: "Column order in the file".into(),
                        url: "https://jira.example/browse/KIT-132".into(),
                        prs: vec![HistoryPr {
                            key: "acme/quarry#27".into(),
                            title: "Fix the column order".into(),
                            state: "closed".into(),
                            day: "5 Nov".into(),
                            place: "quarry #27".into(),
                            url: "https://github.com/acme/quarry/pull/27".into(),
                        }],
                    }],
                    prs: Vec::new(),
                },
            ],
        });
        fixed
    }
}
