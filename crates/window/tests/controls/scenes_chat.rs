use super::scene::{Scene, Target};
use super::worlds::Worlds;
use crate::common::fixed::TICKETS_WORLD;
use prw_window::pane::Pane;

const WORKING: &str = include_str!("../worlds/chat-working.json");
const SEND_AGAIN: &str = include_str!("../worlds/chat-send-again.json");
const START_AGAIN: &str = include_str!("../worlds/chat-start-again.json");
const EDIT: &str = include_str!("../worlds/chat-draft-edit.json");
const WIDGET: &str = include_str!("../worlds/chat-widget.json");
const SENT_PICTURE: &str = include_str!("../worlds/chat-sent-picture.json");
const QUIET: &str = include_str!("../worlds/chat-quiet.json");

const OPEN: Target = Target::label("New chat");
const TWO_CHATS: &[Target] = &[OPEN, OPEN];
const MANY_CHATS: &[Target] = &[OPEN, OPEN, OPEN, OPEN, OPEN, OPEN, OPEN, OPEN, OPEN, OPEN];
const MANY_CHATS_LISTED: &[Target] = &[
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    OPEN,
    Target::label("More chats"),
];

pub struct ChatScenes;

impl ChatScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("Chat › New chat", Pane::Chat, Worlds::prs).sends("POST /api/chat/open"),
            Scene::of("Chat › Clear", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .sends("POST /api/chat/clear"),
            Scene::of("Chat › Hide Chat", Pane::Chat, Worlds::prs)
                .after(TWO_CHATS)
                .hides("Hide Chat"),
            Scene::of("Chat › More chats", Pane::Chat, Worlds::prs)
                .after(MANY_CHATS)
                .shows("Open Chat"),
            Scene::of("Chat › Open Chat", Pane::Chat, Worlds::prs)
                .after(MANY_CHATS_LISTED)
                .hides("Open Chat"),
            Scene::of("Chat › Picture or file\u{2026}", Pane::Chat, Worlds::prs)
                .after(&[OPEN, Target::label("Attach")])
                .hides("Picture or file\u{2026}"),
            Scene::of("Chat › Open shot.png", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", SENT_PICTURE)
            })
            .after(&[OPEN])
            .shows("Close the picture"),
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
            Scene::of("Chat › Post the note", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", WIDGET)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/widget"),
            Scene::of("Chat › Chat about this", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", WIDGET)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/widget/close"),
            Scene::of("Chat › Dismiss", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", WIDGET)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/widget/close"),
            Scene::of("Chat › Undo", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .sends("POST /api/chat/undo"),
            Scene::of("Chat › Sonnet", Pane::Chat, Worlds::prs)
                .after(&[OPEN, Target::label("Opus \u{b7} medium")])
                .sends("POST /api/chat/model"),
            Scene::of("Chat › Stop", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", WORKING)
            })
            .after(&[OPEN])
            .sends("POST /api/chat/stop"),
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
            Scene::of("My tickets › Chat about API-40", Pane::Tickets, || {
                Worlds::tickets(TICKETS_WORLD)
            })
            .sends("POST /api/chat/open"),
            Scene::of(
                "My tickets › Chat about API-31, new messages",
                Pane::Tickets,
                || Worlds::tickets(TICKETS_WORLD),
            )
            .sends("POST /api/chat/open"),
            Scene::of(
                "My tickets › Chat about A booking cancelled after check-in: refund the price, or keep the fee?",
                Pane::Tickets,
                Worlds::asks,
            )
            .sends("POST /api/chat/open"),
            Self::chip("Chat › Stand-up"),
            Self::chip("Chat › What waits on whom"),
            Self::chip("Chat › Overnight"),
            Self::chip("Chat › Sprint end"),
            Self::chip("Chat › Jira vs reality"),
            Scene::of("Chat › Why is it stuck?", Pane::Tickets, || {
                Worlds::tickets(TICKETS_WORLD).answering("/api/chat", QUIET)
            })
            .after(&[Target::label("Chat about API-40")])
            .sends("POST /api/chat/send"),
            Scene::of("My PRs › Chat about api#221", Pane::List, Worlds::prs)
                .sends("POST /api/chat/open"),
            Scene::of("Sidebar › Chat about api", Pane::Sidebar, Worlds::prs)
                .sends("POST /api/chat/open"),
            Scene::of("My PRs › Ask \u{203a}", Pane::List, Worlds::prs)
                .after(&[Target::row("Retry upload on timeout")])
                .hovering(Target::label("Teammate's approval"))
                .sends("POST /api/chat/open"),
        ]
    }

    fn chip(key: &'static str) -> Scene {
        Scene::of(key, Pane::Chat, || {
            Worlds::prs().answering("/api/chat", QUIET)
        })
        .after(&[OPEN])
        .sends("POST /api/chat/send")
    }
}
