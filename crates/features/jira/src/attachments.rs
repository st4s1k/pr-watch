use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Reply};
use prw_types::TicketKey;

use crate::{failure, Word};

pub(crate) struct Attachments<'a> {
    board: &'a dyn TicketBoard,
    key: &'a str,
    dir: &'a str,
}

impl Attachments<'_> {
    fn safe(name: &str) -> String {
        name.chars()
            .map(|c| {
                if c.is_alphanumeric() || "_.-".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }

    pub(crate) fn run(word: &Word, key: &str, dir: &str) -> Reply {
        let board = word.open_board()?;
        Attachments { board, key, dir }.save()
    }

    fn save(&self) -> Reply {
        let key: TicketKey = self.key.parse()?;
        let dir = self.dir;
        let issue = self
            .board
            .read_ticket(&key, TicketScope::Attachments)
            .map_err(failure)?;
        let mut files = issue.attachments;
        if files.is_empty() {
            return Ok(format!("{key}: no attachments\n"));
        }
        fs::create_dir_all(dir).map_err(|why| usage(format!("{dir}: {why}")))?;
        let names: Vec<String> = files.iter().map(|file| file.filename.clone()).collect();
        files.sort_by_key(|file| (file.filename.clone(), file.created.clone()));
        let mut out = String::new();
        for file in &files {
            let plain = Self::safe(&file.filename);
            let kept = if names
                .iter()
                .filter(|other| **other == file.filename)
                .count()
                > 1
            {
                format!("{}-{plain}", file.id)
            } else {
                plain
            };
            let path = Path::new(dir).join(kept);
            if fs::metadata(&path).map_or(true, |meta| meta.len() != file.size) {
                let bytes = self.board.attachment_bytes(&file.id).map_err(failure)?;
                fs::write(&path, bytes)
                    .map_err(|why| usage(format!("{}: {why}", path.display())))?;
            }
            let _ = writeln!(
                out,
                "{} {} {} {}",
                path.display(),
                file.size,
                file.author,
                file.created
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/attachments.rs"]
mod tests;
