//! The sessions of a chat's card: the Ticket chat's are its story's (its tickets and their PRs); the New ticket chat's
//! is the one that said a ticket is needed.
use prw_chat::card::Card;
use prw_core::chat::{Chat, TICKET};
use prw_core::store::Connection;

/// The card of a chat.
pub struct ChatCard;

impl ChatCard {
    pub fn of(conn: &Connection, chat: &Chat) -> Card {
        if chat.spec == TICKET {
            let (keys, prs) = prw_tickets::Others {
                key: chat.args["key"].as_str().unwrap_or(""),
            }
            .card(conn);
            return Card {
                keys,
                prs,
                ids: Vec::new(),
            };
        }
        let asked = chat.args["needed"]
            .as_str()
            .and_then(|id| prw_tickets::Asks::get(conn, id));
        Card {
            ids: asked
                .and_then(|ask| ask["session"].as_str().map(String::from))
                .into_iter()
                .collect(),
            ..Card::default()
        }
    }
}
