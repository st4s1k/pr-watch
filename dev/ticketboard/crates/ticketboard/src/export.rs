use std::fs;
use std::path::Path;

use crate::jiraapi::Jira;
use crate::xml::IssueXml;
use crate::Error;

pub struct Export;

struct Fetched {
    key: String,
    text: String,
}

impl Export {
    pub fn save(jira: &Jira, folder: &Path, story: &str) -> Result<Vec<String>, Error> {
        let story_text = Self::fetch(jira, story)?;
        let subs = IssueXml::of(&story_text).item().subtasks();
        let mut fetched = Vec::with_capacity(1 + subs.len());
        fetched.push(Fetched {
            key: story.to_string(),
            text: story_text,
        });
        for key in subs {
            let text = Self::fetch(jira, &key)?;
            fetched.push(Fetched { key, text });
        }
        let mut saved = Vec::with_capacity(fetched.len());
        for item in fetched {
            Self::write(folder, &item.key, &item.text)?;
            saved.push(item.key);
        }
        Ok(saved)
    }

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
