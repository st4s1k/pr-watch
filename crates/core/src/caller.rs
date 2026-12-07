use crate::chat::Chat;
use crate::store::Connection;

const LONGEST_DEED: usize = 160;

pub enum Caller {
    You,
    Chat(Box<Chat>),
    Session(String),
}

impl Caller {
    pub fn of(conn: &Connection) -> Self {
        Self::named(
            conn,
            &std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default(),
        )
    }

    pub fn named(conn: &Connection, id: &str) -> Self {
        if id.is_empty() {
            return Self::You;
        }
        Chat::for_session(conn, id).map_or_else(
            || Self::Session(id.to_string()),
            |chat| Self::Chat(Box::new(chat)),
        )
    }

    pub fn by(&self) -> String {
        match self {
            Self::You => "you".to_string(),
            Self::Chat(_) => "you via chat".to_string(),
            Self::Session(id) => format!("session {id}"),
        }
    }

    pub fn pressed(&self, words: &[&str]) -> String {
        self.did(&format!("prw {}", words.join(" ")))
    }

    pub fn did(&self, what: &str) -> String {
        let mut what = what.to_string();
        if what.chars().count() > LONGEST_DEED {
            what = what.chars().take(LONGEST_DEED - 1).collect();
            what.push('…');
        }
        format!("pressed: {what} ({})", self.by())
    }
}

#[cfg(test)]
#[path = "tests/caller.rs"]
mod tests;
