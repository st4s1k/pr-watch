//! Claude Code's own list of its running sessions (`<claude folder>/sessions/<pid>.json`): the sessions you open
//! yourself. Read only. A session PR Watch started (its record knows the Claude session), a headless run (`claude -p`,
//! the queue runner's builds) and a process that is gone are not yours.
use std::path::PathBuf;

use prw_core::computer::Computer;
use prw_usage::units;
use serde_json::Value;

use crate::record::Record;

/// A session of yours that runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub pid: u32,
    /// Claude Code's own session id.
    pub session: String,
    /// The name you gave it (or Claude Code did); empty for none.
    pub name: String,
    /// The folder it works in.
    pub folder: String,
    /// It works on a request now; false: it waits for you.
    pub busy: bool,
    /// A prompt in its window holds it (its file says "waiting"): it cannot answer before you do.
    pub waiting: bool,
    /// Where it takes Claude Code's session messages (`uds:<socket>`); empty: it takes none.
    pub socket: String,
    /// When its process started and when its file last changed, in seconds.
    pub started: i64,
    pub updated: i64,
}

impl Listed {
    /// The folder of Claude Code's session files.
    fn folder() -> Option<PathBuf> {
        units::claude_dir().map(|dir| dir.join("sessions"))
    }

    fn read(file: &Value) -> Option<Listed> {
        let (session, folder) = (file["sessionId"].as_str()?, file["cwd"].as_str()?);
        let ms = |key: &str| file[key].as_i64().unwrap_or(0) / 1000;
        Some(Listed {
            pid: u32::try_from(file["pid"].as_u64()?).ok()?,
            session: session.to_string(),
            name: file["name"].as_str().unwrap_or("").to_string(),
            folder: folder.to_string(),
            busy: file["status"]
                .as_str()
                .is_some_and(|status| status != "idle"),
            waiting: file["status"] == "waiting",
            socket: file["messagingSocketPath"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            started: ms("startedAt"),
            updated: ms("updatedAt"),
        })
        .filter(|one| !one.session.is_empty() && !one.folder.is_empty())
        .filter(|_| file["entrypoint"] != "sdk-cli")
    }

    /// The sessions you run now, the most recent first: one row per Claude session (its newest process); none that `ours`
    /// (PR Watch's session records) started.
    pub fn yours(ours: &[Record]) -> Vec<Listed> {
        let Some(files) = Self::folder().and_then(|folder| std::fs::read_dir(folder).ok()) else {
            return Vec::new();
        };
        let mut found: Vec<Listed> = Vec::new();
        for path in files.flatten().map(|file| file.path()) {
            let one = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|file| Self::read(&file))
                .filter(|one| Computer::alive(one.pid))
                .filter(|one| !ours.iter().any(|record| record.claude == one.session));
            let Some(one) = one else {
                continue;
            };
            match found.iter_mut().find(|had| had.session == one.session) {
                Some(had) if had.updated >= one.updated => {}
                Some(had) => *had = one,
                None => found.push(one),
            }
        }
        found.sort_by_key(|one| std::cmp::Reverse(one.updated));
        found
    }

    /// The session of yours that runs the process whose parents are `ancestors`: the one whose Claude Code is among them.
    pub fn calling(ours: &[Record], ancestors: &[u32]) -> Option<Listed> {
        Self::yours(ours)
            .into_iter()
            .find(|one| ancestors.contains(&one.pid))
    }
}
