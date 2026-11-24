use prw_chat::card::Card;
use prw_core::chat::Chat;
use prw_core::store::Connection;

/// The card of a chat.
pub struct ChatCard;

impl ChatCard {
    pub fn of(conn: &Connection, chat: &Chat) -> Card {
        if let Some(key) = chat.args["key"].as_str() {
            let (keys, prs) = prw_tickets::Others { key }.card(conn);
            return Card {
                keys,
                prs,
                ids: Vec::new(),
            };
        }
        if let Some(pr) = chat.args["pr"].as_str() {
            return Card {
                prs: vec![pr.to_string()],
                ..Card::default()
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
