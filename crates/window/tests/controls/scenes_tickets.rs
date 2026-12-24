use super::scene::{Scene, Target};
use super::worlds::Worlds;
use crate::common::fixed::{
    ACTIONS_WORLD, STAGES_TICKETS_WORLD, STARTED_WORLD, STEPS_TICKETS_WORLD,
};
use eframe::egui::Role;
use prw_window::pane::Pane;

const CHAT_NEEDED: &str = include_str!("../worlds/chat-ticket-needed.json");
const NEEDED_IN_CHAT: &str = include_str!("../worlds/needed-chat.json");
const NOTE_WORLD: &str = r#"{
  "login": true,
  "kept": true,
  "lastRead": "as of 14:41",
  "note": "",
  "stale": false,
  "refused": false,
  "count": 0,
  "waiting": 1,
  "checking": false,
  "startFull": false,
  "versions": { "API-301": "11" },
  "questions": [
    {
      "key": "API-301",
      "id": "q1",
      "kind": "blocks",
      "title": "A booking cancelled after check-in: refund the price, or keep the fee?",
      "role": "Architect",
      "at": "2026-11-23T14:30:00Z",
      "blocks": "AC 3",
      "answer": null
    },
    {
      "key": "API-301",
      "id": "q2",
      "kind": "note",
      "title": "CI skips the nightly smoke test on forks.",
      "role": "Engineer",
      "at": "2026-11-23T14:35:00Z",
      "blocks": "",
      "answer": null
    }
  ],
  "groups": []
}"#;

const ROUND_WORLD: &str = r#"{
  "login": true,
  "kept": true,
  "lastRead": "as of 14:41",
  "note": "",
  "stale": false,
  "refused": false,
  "count": 1,
  "waiting": 1,
  "checking": false,
  "startFull": false,
  "versions": { "API-10": "11" },
  "questions": [],
  "groups": [
    {
      "id": "sprint:24",
      "title": "Sprint 24",
      "fold": true,
      "open": true,
      "sprints": [
        {
          "id": "status:24:in-progress",
          "title": "In Progress",
          "open": true,
          "rows": [
            {
              "key": "API-10",
              "title": "Refund after check-in",
              "status": "In Progress",
              "tone": "prog",
              "work": { "key": "API-10", "parts": [] },
              "card": {
                "questions": [
                  {
                    "key": "API-10",
                    "text": "Keep the fee on late cancel?",
                    "round": [
                      {
                        "n": 0,
                        "text": "Keep the fee on late cancel?",
                        "recommended": "Keep the fee.",
                        "said": ""
                      }
                    ]
                  }
                ]
              }
            }
          ]
        }
      ]
    }
  ]
}"#;

const STARTED_ROW: Target = Target::row("Cancel the order state");
const ASKING_ROW: Target = Target::row("Refund after check-in");
const STAGES_DETAIL: Target = Target::label("Open Detail for API-212");
const STEPS_DETAIL: Target = Target::label("Open Detail for API-230");

pub struct TicketScenes;

impl TicketScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("My tickets › Refresh My tickets", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/read"),
            Scene::of("My tickets › Start", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .after(&[Target::label("Start")])
            .pressing(Target::last("Start"))
            .sends("POST /api/tickets/start"),
            Scene::of("My tickets › Resume", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/start"),
            Scene::of("My tickets › Stop", Pane::Tickets, || {
                Worlds::tickets(STARTED_WORLD)
            })
            .after(&[
                STARTED_ROW,
                Target::role(Role::Button, "Plan \u{b7} 2 items"),
            ])
            .sends("POST /api/tickets/stop")
            .asks(Target::last("Stop")),
            Scene::of("My tickets › Claim", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/unclaim")
            .asks(Target::last("Claim")),
            Scene::of("My tickets › Fully automatic", Pane::Tickets, || {
                Worlds::tickets(STARTED_WORLD)
            })
            .after(&[
                STARTED_ROW,
                Target::role(Role::Button, "Plan \u{b7} 2 items"),
            ])
            .sends("POST /api/tickets/auto"),
            Scene::of("My tickets › Move", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/jiramove"),
            Scene::of("My tickets › Close", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/jiramove"),
            Scene::of("My tickets › Not now", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/jiramove"),
            Scene::of("My tickets › Open terminal", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("GET /api/sessions/screen"),
            Scene::of("My tickets › Stages", Pane::Tickets, || {
                Worlds::tickets(STAGES_TICKETS_WORLD)
            })
            .after(&[STAGES_DETAIL])
            .sends("GET /api/stages"),
            Scene::of("My tickets › Expand ticket", Pane::Tickets, || {
                Worlds::tickets(STAGES_TICKETS_WORLD)
            })
            .after(&[STAGES_DETAIL])
            .sends("GET /api/tickets/comments"),
            Scene::of("My tickets › Open image-1.png", Pane::Tickets, || {
                Worlds::pictured("image-1.png")
            })
            .after(&[STAGES_DETAIL, Target::label("Description")])
            .shows("Close the picture"),
            Scene::of("My tickets › Questions", Pane::Tickets, Worlds::asks)
                .hides("A booking cancelled after check-in: refund the price, or keep the fee?"),
            Scene::of(
                "My tickets › Dismiss CI skips the nightly smoke test on forks.",
                Pane::Tickets,
                || Worlds::tickets(NOTE_WORLD),
            )
            .sends("POST /api/tickets/question-dismiss"),
            Scene::of("My tickets › Build it", Pane::Tickets, Worlds::asks)
                .sends("POST /api/tickets/build"),
            Scene::of("My tickets › Pick a choice", Pane::Tickets, Worlds::asks)
                .after(&[Target::row("Pick the target branch")])
                .pressing(Target::label("release/2.4"))
                .sends("POST /api/tickets/choose"),
            Scene::of("My tickets › Accept recommended", Pane::Tickets, || {
                Worlds::tickets(ROUND_WORLD)
            })
            .after(&[ASKING_ROW])
            .sends("POST /api/tickets/mark"),
            Scene::of("Detail › Accept recommended", Pane::Tickets, || {
                Worlds::tickets(ROUND_WORLD)
            })
            .after(&[Target::label("Open Detail for API-10")])
            .sends("POST /api/tickets/mark"),
            Scene::of("My tickets › Open a ticket", Pane::Tickets, Worlds::asks)
                .sends("POST /api/newticket/needed/open"),
            Scene::of("My tickets › Chat about it", Pane::Tickets, Worlds::asks)
                .sends("POST /api/newticket/needed/open"),
            Scene::of("My tickets › Not needed", Pane::Tickets, Worlds::asks)
                .sends("POST /api/newticket/needed/dismiss"),
            Scene::of("My tickets › Open the chat", Pane::Tickets, || {
                let mut fixed = Worlds::asks();
                fixed.needed = Some(NEEDED_IN_CHAT);
                fixed
            })
            .sends("POST /api/chat/open"),
            Scene::of("Chat › Open a ticket\u{2026}", Pane::Chat, || {
                Worlds::asks().answering("/api/chat", CHAT_NEEDED)
            })
            .after(&[Target::label("New chat")])
            .sends("POST /api/newticket/needed/open"),
            Scene::of("Chat › Chat about it", Pane::Chat, || {
                Worlds::asks().answering("/api/chat", CHAT_NEEDED)
            })
            .after(&[Target::label("New chat")])
            .sends("POST /api/newticket/needed/open"),
            Scene::of("Chat › Not needed", Pane::Chat, || {
                Worlds::asks().answering("/api/chat", CHAT_NEEDED)
            })
            .after(&[Target::label("New chat")])
            .sends("POST /api/newticket/needed/dismiss"),
            Scene::of(
                "My tickets › A ticket is needed",
                Pane::Tickets,
                Worlds::asks,
            )
            .pressing(Target::label("Refresh My tickets"))
            .sends("GET /api/newticket/needed"),
            Scene::of("My tickets › Draft", Pane::Tickets, Worlds::asks)
                .after(&[ASKING_ROW])
                .pressing(Target::label("Draft · jira-comment-API-301.md"))
                .sends("GET /api/tickets/draft?key=API-301&name=jira-comment-API-301.md"),
            Scene::of("My tickets › Tick a step", Pane::Tickets, || {
                Worlds::tickets(STEPS_TICKETS_WORLD)
            })
            .after(&[STEPS_DETAIL])
            .pressing(Target::role(Role::CheckBox, "Tell support about the cap"))
            .sends("POST /api/tickets/steps"),
            Scene::of("My tickets › Give a step", Pane::Tickets, || {
                Worlds::tickets(STEPS_TICKETS_WORLD)
            })
            .after(&[STEPS_DETAIL, Target::role(Role::ComboBox, "Agent")])
            .pressing(Target::role(Role::Button, "You"))
            .sends("POST /api/tickets/steps"),
            Scene::of("My tickets › Done", Pane::Tickets, || {
                Worlds::tickets(STEPS_TICKETS_WORLD)
            })
            .after(&[STEPS_DETAIL])
            .pressing(Target::role(Role::Button, "Done"))
            .sends("POST /api/tickets/steps"),
            Scene::of(
                "My tickets › Open Detail for API-212",
                Pane::Tickets,
                || Worlds::tickets(STAGES_TICKETS_WORLD),
            )
            .shows("Expand ticket"),
        ]
    }
}
