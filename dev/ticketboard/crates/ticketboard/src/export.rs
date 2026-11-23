//! The board's own Jira exports: one ticket's XML saved as `<folder>/<key>.xml` in the story's folder, the story's and
//! each subtask it lists. The board reads only these, never what another tool writes.
use std::fs;
use std::path::Path;

use crate::jiraapi::Jira;
use crate::xml::IssueXml;
use crate::Error;

pub struct Export;

impl Export {
    /// The export of `story` and of each subtask it lists, saved in `folder` (each a temp file, then renamed): the keys
    /// saved, the story first. An answer that is not the ticket's XML saves nothing.
    pub fn save(jira: &Jira, folder: &Path, story: &str) -> Result<Vec<String>, Error> {
        let text = Self::fetch(jira, story)?;
        Self::write(folder, story, &text)?;
        let mut saved = vec![story.to_string()];
        for sub in IssueXml::of(&text).item().subtasks() {
            let text = Self::fetch(jira, &sub)?;
            Self::write(folder, &sub, &text)?;
            saved.push(sub);
        }
        Ok(saved)
    }

    /// The ticket's XML export, checked to be the ticket's.
    fn fetch(jira: &Jira, key: &str) -> Result<String, Error> {
        let path = format!("/si/jira.issueviews:issue-xml/{key}/{key}.xml");
        let text = jira
            .text(&path, "application/xml")
            .map_err(|fail| Error::jira_call(&fail))?;
        let inside = IssueXml::of(&text).all("key");
        if inside.iter().any(|found| found.trim() == key) {
            return Ok(text);
        }
        Err(Error::NotIssueXml {
            key: key.to_string(),
            bytes: text.len(),
            head: text.chars().take(200).collect(),
        })
    }

    /// `<folder>/<key>.xml` written whole: a temp file, then renamed.
    fn write(folder: &Path, key: &str, text: &str) -> Result<(), Error> {
        let (file, temp) = (
            folder.join(format!("{key}.xml")),
            folder.join(format!("{key}.xml.{}.tmp", std::process::id())),
        );
        let wrote = fs::create_dir_all(folder)
            .and_then(|()| fs::write(&temp, text))
            .and_then(|()| fs::rename(&temp, &file));
        wrote.map_err(|why| Error::Write {
            file: file.display().to_string(),
            why: why.to_string(),
        })
    }
}

#[cfg(test)]
#[path = "tests/export.rs"]
mod tests;
