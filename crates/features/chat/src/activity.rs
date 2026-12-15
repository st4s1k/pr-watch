use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_sessions::did::{Done, DoneKind};
use prw_sessions::now::Transcript;
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::clock;
use serde_json::{json, Value};

struct SeenFile {
    path: String,
    name: String,
    edited: bool,
}

pub struct TurnActivity;

impl TurnActivity {
    fn file_name(path: &str) -> String {
        Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or(path)
            .to_string()
    }

    fn thinking(session: Option<&Record>) -> String {
        let Some(record) = session else {
            return String::new();
        };
        let Some(conv) = record.conversation.as_ref() else {
            return String::new();
        };
        let Some(log) = SessionLog::of(record.cli, Path::new(&record.folder), conv) else {
            return String::new();
        };
        let Some(path) = log.path().to_str() else {
            return String::new();
        };
        Transcript::for_cli(record.cli, path)
            .latest_thinking()
            .unwrap_or_default()
    }

    pub fn collect(
        conn: &Db,
        session_id: &str,
        session: Option<&Record>,
        now: i64,
        live: bool,
    ) -> Option<Value> {
        let rows = Done::of(conn, session_id).ok().unwrap_or_default();
        let mut commands: Vec<Value> = Vec::new();
        let mut files: Vec<SeenFile> = Vec::new();
        let mut earliest: Option<i64> = None;

        for row in rows.into_iter().filter(|row| !row.book) {
            if row.at > 0 {
                earliest = Some(earliest.map_or(row.at, |prev| prev.min(row.at)));
            }
            if row.target.is_empty() {
                continue;
            }
            match row.kind {
                DoneKind::Command => {
                    commands.push(json!({"command": row.target, "failed": row.failed}));
                }
                DoneKind::Read | DoneKind::Edit => {
                    let edited = row.kind == DoneKind::Edit;
                    if let Some(existing) = files.iter_mut().find(|seen| seen.path == row.target) {
                        existing.edited |= edited;
                    } else {
                        let name = Self::file_name(&row.target);
                        files.push(SeenFile {
                            path: row.target,
                            name,
                            edited,
                        });
                    }
                }
                DoneKind::Book | DoneKind::Other => {}
            }
        }

        let began = Done::turn_began(conn, session_id).or(earliest).unwrap_or(0);
        let duration_secs = if began > 0 { (now - began).max(0) } else { 0 };
        let thinking = Self::thinking(session);
        let has_trace = !commands.is_empty() || !files.is_empty() || !thinking.is_empty();
        if !has_trace && duration_secs == 0 && !(live && began > 0) {
            return None;
        }
        let files_json: Vec<Value> = files
            .into_iter()
            .map(|seen| json!({"path": seen.path, "name": seen.name, "edited": seen.edited}))
            .collect();
        let started_at = if began > 0 {
            clock::stamp(began)
        } else {
            String::new()
        };
        Some(json!({
            "startedAt": started_at,
            "durationSecs": duration_secs,
            "thinking": thinking,
            "commands": commands,
            "files": files_json,
        }))
    }
}
