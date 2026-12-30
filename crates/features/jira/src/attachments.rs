use std::fs;
use std::path::{Component, Path, PathBuf};

use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Failure, Reply};
use prw_types::safefile::SafeFile;
use prw_types::TicketKey;

use crate::{failure, Word};

pub(crate) struct Attachments<'a> {
    board: &'a dyn TicketBoard,
    key: &'a str,
    dir: &'a str,
}

impl Attachments<'_> {
    fn safe_id(id: &str) -> Result<&str, Failure> {
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(usage(format!("invalid attachment id: {id}")));
        }
        Ok(id)
    }

    fn safe(name: &str) -> Result<String, Failure> {
        if name.is_empty()
            || name.contains(['/', '\\', '\0'])
            || matches!(name, "." | "..")
            || Path::new(name).is_absolute()
        {
            return Err(usage(format!("invalid attachment filename: {name}")));
        }
        let cleaned: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || "_.-".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if cleaned.is_empty() || matches!(cleaned.as_str(), "." | "..") {
            return Err(usage(format!("invalid attachment filename: {name}")));
        }
        Ok(cleaned)
    }

    fn inside(dir: &Path, name: &str) -> Result<PathBuf, Failure> {
        let mut parts = Path::new(name).components();
        if !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        ) {
            return Err(usage(format!("invalid attachment filename: {name}")));
        }
        let path = dir.join(name);
        if path.parent() != Some(dir) {
            return Err(usage(format!("invalid attachment filename: {name}")));
        }
        Ok(path)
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
        SafeFile::create_private_dir(Path::new(dir))
            .map_err(|why| usage(format!("{dir}: {why}")))?;
        let names: Vec<String> = files.iter().map(|file| file.filename.clone()).collect();
        files.sort_by_key(|file| (file.filename.clone(), file.created.clone()));
        let mut out = String::new();
        for file in &files {
            let id = Self::safe_id(&file.id)?;
            let plain = Self::safe(&file.filename)?;
            let kept = if names
                .iter()
                .filter(|other| **other == file.filename)
                .count()
                > 1
            {
                format!("{id}-{plain}")
            } else {
                plain
            };
            let path = Self::inside(Path::new(dir), &kept)?;
            if fs::metadata(&path).map_or(true, |meta| meta.len() != file.size) {
                let bytes = self.board.attachment_bytes(id).map_err(failure)?;
                SafeFile::write_private(&path, &bytes)
                    .map_err(|why| usage(format!("{}: {why}", path.display())))?;
            }
            let line = format!(
                "{} {} {} {}\n",
                path.display(),
                file.size,
                file.author,
                file.created
            );
            out.push_str(&line);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/attachments.rs"]
mod tests;
