use std::path::PathBuf;

use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_store::chat::Chat;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

const TICKET_WORK: &str = "ticket-work";
const FIRST: &str = "chat-first";

pub(crate) struct Origin {
    pub(crate) ticket: String,
    pub(crate) repo: String,
    pub(crate) pr: String,
    pub(crate) folder: PathBuf,
    pub(crate) first: String,
}

impl Origin {
    pub(crate) fn of(state_dir: &StateDir, conn: &Db, chat: &Chat) -> Origin {
        let key = chat.args["key"].as_str().unwrap_or("");
        let own = state_dir.chat_folder(&chat.id);
        let first = Keep::on(conn)
            .note_get(FIRST, &chat.id)
            .ok()
            .flatten()
            .unwrap_or_default();
        if let Some(pr) = chat.args["pr"]
            .as_str()
            .and_then(|pr| pr.parse::<PrKey>().ok())
        {
            let folder = Self::your_folder(state_dir, pr.repo()).unwrap_or(own);
            return Origin {
                ticket: key.into(),
                repo: pr.repo().into(),
                pr: pr.number().to_string(),
                folder,
                first,
            };
        }
        if key.is_empty() {
            let repo = chat.args["repo"].as_str().unwrap_or("");
            let folder = chat.args["folder"]
                .as_str()
                .map(PathBuf::from)
                .or_else(|| Self::your_folder(state_dir, repo))
                .unwrap_or(own);
            return Origin {
                ticket: chat.id.clone(),
                repo: repo.into(),
                pr: String::new(),
                folder,
                first,
            };
        }
        let holder = if chat.args["question"].is_string() {
            chat.id.clone()
        } else {
            key.into()
        };
        let folder = TicketKey::parse_unit(key)
            .map(|(ticket, _)| state_dir.ticket_work(&ticket))
            .unwrap_or(own);
        Origin {
            ticket: holder,
            repo: Self::repo_of_ticket(conn, chat, key),
            pr: String::new(),
            folder,
            first,
        }
    }

    fn your_folder(state_dir: &StateDir, repo: &str) -> Option<PathBuf> {
        let name = repo.parse().ok()?;
        Settings::of(state_dir)
            .repo(&name)
            .and_then(|repo| repo.your_folder())
    }

    pub(crate) fn keep_first(conn: &Db, chat_id: &str, first: &str) {
        Keep::on(conn)
            .note_put(FIRST, chat_id, first)
            .or_log("chat origin");
    }

    fn repo_of_ticket(conn: &Db, chat: &Chat, key: &str) -> String {
        if let Some(repo) = chat.args["repo"].as_str() {
            return repo.into();
        }
        Self::kept_work(conn, key)["repo"]
            .as_str()
            .unwrap_or("")
            .into()
    }

    pub(crate) fn kept_work(conn: &Db, key: &str) -> Value {
        Keep::on(conn)
            .note_get(TICKET_WORK, key)
            .ok()
            .flatten()
            .and_then(|note| serde_json::from_str(&note).ok())
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/origin.rs"]
mod tests;
