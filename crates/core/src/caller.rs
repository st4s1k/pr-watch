use crate::chat::Chat;
use crate::store::Connection;

const LONGEST_COMMAND: usize = 160;

pub enum Caller {
    You,
    Chat(Chat),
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
        Chat::for_session(conn, id).map_or_else(|| Self::Session(id.to_string()), Self::Chat)
    }

    pub fn by(&self) -> String {
        match self {
            Self::You => "you".to_string(),
            Self::Chat(_) => "you via chat".to_string(),
            Self::Session(id) => format!("session {id}"),
        }
    }

    pub fn pressed(&self, words: &[&str]) -> String {
        let mut command = format!("prw {}", words.join(" "));
        if command.chars().count() > LONGEST_COMMAND {
            command = command.chars().take(LONGEST_COMMAND - 1).collect();
            command.push('…');
        }
        format!("pressed: {command} ({})", self.by())
    }
}

#[cfg(test)]
#[path = "tests/caller.rs"]
mod tests;
