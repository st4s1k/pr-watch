//! `prw jira attachments <KEY> <dir>`: each file under its own name, skipping one already there with the same size.
use std::fs;
use std::path::Path;

use prw_core::wire::{usage, Reply};

use crate::{failure, Word};

/// The files of one issue, saved in a folder.
pub(crate) struct Attachments<'a> {
    pub key: &'a str,
    pub dir: &'a str,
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

    pub(crate) fn run(self, word: &Word) -> Reply {
        let (key, dir) = (self.key, self.dir);
        let jira = word.open()?;
        let issue = jira
            .get(&format!("/rest/api/3/issue/{key}?fields=attachment"))
            .map_err(failure)?;
        let mut files: Vec<_> = issue["fields"]["attachment"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if files.is_empty() {
            return Ok(format!("{key}: no attachments\n"));
        }
        fs::create_dir_all(dir).map_err(|why| usage(format!("{dir}: {why}")))?;
        let name =
            |file: &serde_json::Value| file["filename"].as_str().unwrap_or("file").to_string();
        let names: Vec<String> = files.iter().map(name).collect();
        files.sort_by_key(|file| {
            (
                name(file),
                file["created"].as_str().unwrap_or("").to_string(),
            )
        });
        let mut out = String::new();
        for file in &files {
            let (id, size) = (
                file["id"].as_str().unwrap_or(""),
                file["size"].as_u64().unwrap_or(0),
            );
            let plain = Self::safe(&name(file));
            let kept = if names.iter().filter(|other| **other == name(file)).count() > 1 {
                format!("{id}-{plain}")
            } else {
                plain
            };
            let path = Path::new(dir).join(kept);
            if fs::metadata(&path).map_or(true, |meta| meta.len() != size) {
                let bytes = jira
                    .bytes(&format!("/rest/api/3/attachment/content/{id}"))
                    .map_err(failure)?;
                fs::write(&path, bytes)
                    .map_err(|why| usage(format!("{}: {why}", path.display())))?;
            }
            out.push_str(&format!(
                "{} {size} {} {}\n",
                path.display(),
                file["author"]["displayName"].as_str().unwrap_or(""),
                file["created"].as_str().unwrap_or("")
            ));
        }
        Ok(out)
    }
}
