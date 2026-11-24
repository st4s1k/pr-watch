// The scenes of the chat dock: opening a chat, its thread and the box, Send, Send again, Undo, Stop, End chat session, and the
// draft of the New ticket chat (its row, Create it, Update, and a link taken off in the Draft pane).
use crate::common::fixed::TICKETS_WORLD;
use crate::scene::{Scene, Target};
use crate::worlds::Worlds;
use prw_window::pane::Pane;

const WORKING: &str = include_str!("../worlds/chat-working.json");
const SEND_AGAIN: &str = include_str!("../worlds/chat-send-again.json");
const START_AGAIN: &str = include_str!("../worlds/chat-start-again.json");
const EDIT: &str = include_str!("../worlds/chat-draft-edit.json");

/// New ticket opens the chat that drafts a Jira ticket; the scenes that need an open chat press it first.
const OPEN: Target = Target::label("New ticket");

pub struct ChatScenes;

impl ChatScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("Chat › New ticket", Pane::Chat, Worlds::prs).sends("POST /api/chat/open"),
            Scene::of("Chat › the thread", Pane::Chat, Worlds::prs)
                .pressing(OPEN)
                .sends("GET /api/chat?id=ab12cd34"),
            Scene::of("Chat › the end of the thread", Pane::Chat, Worlds::prs)
                .pressing(OPEN)
                .sends("POST /api/chat/seen"),
            Scene::of("Chat › Send", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .typing("Message", "Is it a Task?")
                .sends("POST /api/chat/send"),
            Scene::of("Chat › Send again", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", SEND_AGAIN)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/send"),
            Scene::of("Chat › Start the session and send", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", START_AGAIN)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/send"),
            Scene::of("Chat › Undo", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .sends("POST /api/chat/undo"),
            Scene::of("Chat › Stop", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", WORKING)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/stop"),
            Scene::of("Chat › End chat session", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .sends("POST /api/chat/close"),
            Scene::of("Chat › the draft", Pane::Chat, Worlds::prs)
                .pressing(OPEN)
                .sends("GET /api/newticket/draft?chat=ab12cd34"),
            Scene::of("Chat › Create it", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .sends("POST /api/newticket/create"),
            Scene::of("Chat › Update", Pane::Chat, || {
                Worlds::prs().answering("/api/newticket/draft", EDIT)
            })
            .after(&[OPEN])
            .pressing(Target::label("Update SHOP-4987"))
            .sends("POST /api/newticket/update"),
            Scene::of("Chat › Remove a link", Pane::Chat, Worlds::prs)
                .after(&[OPEN, Target::label("Open \u{203a}")])
                .pressing(Target::label("Remove relates to SHOP-4664"))
                .sends("POST /api/newticket/unlink"),
            // a ticket's own chat opens from its row's Chat, which says "new messages" when `prw` read that it has some
            Scene::of("My tickets › Chat", Pane::Tickets, || {
                Worlds::tickets(TICKETS_WORLD)
            })
            .pressing(Target::last("Chat"))
            .sends("POST /api/chat/open"),
            Scene::of("My tickets › Chat, new messages", Pane::Tickets, || {
                Worlds::tickets(TICKETS_WORLD)
            })
            .sends("POST /api/chat/open"),
        ]
    }
}
