use prw_chat::card::Card;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};

pub struct ChatCard;

impl ChatCard {
    pub fn of(conn: &Db, chat: &Chat) -> Result<Card, Failure> {
        if let Some(key) = chat.args["key"].as_str() {
            let story = prw_tickets::Others { key }
                .card(conn)
                .map_err(|why| usage(why).as_store())?;
            return Ok(Card {
                keys: story.tickets,
                prs: story.prs,
                ids: Vec::new(),
            });
        }
        if let Some(pr) = chat.args["pr"].as_str() {
            return Ok(Card {
                prs: vec![pr.to_string()],
                ..Card::default()
            });
        }
        let asked = match chat.args["needed"].as_str() {
            Some(id) => prw_tickets::Asks::get_checked(conn, id)?,
            None => None,
        };
        Ok(Card {
            ids: asked
                .and_then(|ask| ask["session"].as_str().map(String::from))
                .into_iter()
                .collect(),
            ..Card::default()
        })
    }
}

#[cfg(test)]
#[path = "tests/card.rs"]
mod tests;
