use std::path::PathBuf;

use prw_core::session::Kind;
use prw_types::computer::Computer;
use prw_usage::units;
use serde_json::Value;

use crate::record::Record;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub pid: u32,
    pub session: String,
    pub name: String,
    pub folder: String,
    pub busy: bool,
    pub waiting: bool,
    pub socket: String,
    pub started: i64,
    pub updated: i64,
}

impl Listed {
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

    fn collect(exclude: impl Fn(&Listed) -> bool) -> Vec<Listed> {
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
                .filter(|one| !exclude(one));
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

    pub fn yours(ours: &[Record]) -> Vec<Listed> {
        Self::collect(|one| {
            ours.iter().any(|record| {
                record
                    .conversation
                    .as_ref()
                    .is_some_and(|conv| conv.as_str() == one.session)
            })
        })
    }

    pub fn with_mine(ours: &[Record]) -> Vec<Listed> {
        Self::collect(|one| {
            ours.iter().any(|record| {
                record.kind != Kind::Mine
                    && record
                        .conversation
                        .as_ref()
                        .is_some_and(|conv| conv.as_str() == one.session)
            })
        })
    }

    pub fn calling(ours: &[Record], ancestors: &[u32]) -> Option<Listed> {
        Self::yours(ours)
            .into_iter()
            .find(|one| ancestors.contains(&one.pid))
    }
}
