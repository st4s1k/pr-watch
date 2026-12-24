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
const CHIPS: &str = include_str!("../worlds/chat-chips.json");
const ROUND: &str = include_str!("../worlds/chat-round.json");
const ROUND_SINGLE: &str = include_str!("../worlds/chat-round-single.json");
const ROUND_PARTIAL: &str = include_str!("../worlds/chat-round-partial.json");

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
            Scene::of("Chat › Clear this chat", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .asks(Target::label(prw_window::chattabview::CLEAR_YES))
                .sends("POST /api/chat/clear"),
            Scene::of("Chat › Chat tabs", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .shows("Left"),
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
            Scene::of("Chat › Accept recommended", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", ROUND_SINGLE)
            })
            .after(&[OPEN])
            .sends("POST /api/tickets/mark"),
            Scene::of("Chat › Accept", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", ROUND)
            })
            .after(&[OPEN])
            .sends("POST /api/tickets/mark"),
            Scene::of("Chat › Accept all (2)", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", ROUND)
            })
            .after(&[OPEN])
            .sends("POST /api/tickets/mark"),
            Scene::of("Chat › Undo", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", ROUND_PARTIAL)
            })
            .after(&[OPEN])
            .sends("POST /api/tickets/mark"),
            Scene::of("Chat › Send", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", ROUND_PARTIAL)
            })
            .after(&[OPEN])
            .typing("Or type another answer\u{2026}", "Keep both")
            .pressing(Target::last("Send"))
            .sends("POST /api/tickets/mark"),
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
            .pressing(Target::label("Update SHOP-8661"))
            .sends("POST /api/newticket/update"),
            Scene::of("Chat › Discard", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .asks(Target::last("Discard"))
                .sends("POST /api/newticket/discard"),
            Scene::of("Chat › Remove a link", Pane::Chat, Worlds::prs)
                .after(&[OPEN, Target::label("Open \u{203a}")])
                .pressing(Target::label("Remove relates to SHOP-8600"))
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
            Scene::of("Chat › Chip", Pane::Chat, || {
                Worlds::prs().answering("/api/chat", CHIPS)
            })
            .after(&[OPEN])
            .pressing(Target::label("Check blockers"))
            .sends("POST /api/chat/send"),
            Scene::of("Chat › Stand-up", Pane::Chat, Worlds::prs)
                .after(&[OPEN])
                .sends("POST /api/chat/send"),
            Scene::of("My PRs › Chat about api#221", Pane::List, Worlds::prs)
                .sends("POST /api/chat/open"),
            Scene::of("Sidebar › Chat about api", Pane::Sidebar, Worlds::prs)
                .sends("POST /api/chat/open"),
            Scene::of("My PRs › Ask \u{203a}", Pane::List, Worlds::prs)
                .after(&[Target::label("Open Detail for api#221")])
                .hovering(Target::label("Teammate's approval"))
                .sends("POST /api/chat/open"),
        ]
    }
}
