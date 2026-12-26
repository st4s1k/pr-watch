use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_types::conversationid::ConversationId;
use prw_types::hostpath::HostPath;
use prw_types::System;
use serde_json::Value;

pub(crate) enum AgyWorkspace {
    Folder(PathBuf),
    Missing,
    NoStore,
}

impl AgyWorkspace {
    pub(crate) fn lookup(dir: Option<PathBuf>, id: &ConversationId) -> Self {
        let Some(db) = dir.map(|root| root.join("conversation_summaries.db")) else {
            return Self::NoStore;
        };
        if !db.is_file() {
            return Self::NoStore;
        }
        match Self::query_uris(&db, id) {
            Ok(Some(raw)) => Self::first_folder(&raw).map_or(Self::Missing, Self::Folder),
            Ok(None) => Self::Missing,
            Err(why) => {
                crate::log::action(&format!(
                    "agy conversation_summaries.db unreadable for {id}: {why}"
                ));
                Self::Missing
            }
        }
    }

    pub(crate) fn matches(&self, folder: &Path) -> bool {
        match self {
            Self::Folder(bound) => HostPath::same(bound, folder) && bound.is_dir(),
            Self::Missing => false,
            Self::NoStore => folder.is_dir(),
        }
    }

    fn decode_percent(raw: &str) -> String {
        let bytes = raw.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Some(byte) = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .ok()
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8(out).unwrap_or_else(|_| raw.to_string())
    }

    fn first_folder(raw: &str) -> Option<PathBuf> {
        let parsed: Value = serde_json::from_str(raw).ok()?;
        let uri = parsed.as_array()?.first()?.as_str()?;
        let decoded = Self::decode_percent(uri);
        let path = HostPath::from_file_uri(System::current(), &decoded).unwrap_or(decoded);
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    fn query_uris(db: &Path, id: &ConversationId) -> rusqlite::Result<Option<String>> {
        let flags =
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(db, flags)?;
        conn.busy_timeout(Duration::from_millis(200))?;
        let mut stmt = conn.prepare(
            "SELECT workspace_uris FROM conversation_summaries WHERE conversation_id = ?1",
        )?;
        let mut rows = stmt.query([id.as_str()])?;
        match rows.next()? {
            Some(row) => Ok(Some(row.get(0)?)),
            None => Ok(None),
        }
    }
}
