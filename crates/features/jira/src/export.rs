use prw_types::binary::Binary;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::config::Settings;

use prw_core::git::Git;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Failure, Reply};
use prw_types::safefile::SafeFile;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;

use crate::{failure, Filing, IssueXml};

pub(crate) struct Export<'a> {
    board: &'a dyn TicketBoard,
    git: Option<&'a dyn Git>,
    state_dir: &'a StateDir,
}

impl<'a> Export<'a> {
    pub(crate) fn new(
        board: &'a dyn TicketBoard,
        git: Option<&'a dyn Git>,
        state_dir: &'a StateDir,
    ) -> Self {
        Self {
            board,
            git,
            state_dir,
        }
    }

    fn xml(&self, key: &str) -> Result<String, Failure> {
        let parsed: TicketKey = key.parse()?;
        let text = self.board.export_xml(&parsed).map_err(failure)?;
        if IssueXml::of(&text)
            .all("key")
            .iter()
            .any(|found| found.trim() == key)
        {
            Ok(text)
        } else {
            let head: String = text.chars().take(200).collect();
            Err(usage(format!(
                "{key} returned {} bytes that are not issue XML (a login page means the token is wrong). The first 200: {head}",
                text.len()
            )))
        }
    }

    fn value(export: &str, tag: &str) -> String {
        IssueXml::text(IssueXml::of(export).item().field(tag))
    }

    fn write(file: &Path, text: &str) -> Result<(), Failure> {
        if let Some(folder) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
            SafeFile::create_private_dir(folder)
                .map_err(|why| usage(format!("{}: {why}", folder.display())))?;
        }
        SafeFile::write_private(file, text.as_bytes())
            .map_err(|why| usage(format!("{}: {why}", file.display())))
    }

    pub fn fetch(&self, key: &str, file: Option<&str>) -> Reply {
        let text = self.xml(key)?;
        match file {
            Some(file) => {
                Self::write(Path::new(file), &text)?;
                Ok(format!("{file}\n"))
            }
            None => Ok(text),
        }
    }

    pub fn root(&self, keys: &[&str]) -> Reply {
        let mut out = String::new();
        for key in keys {
            let export = self.xml(key)?;
            let (kind, parent) = (Self::value(&export, "type"), Self::value(&export, "parent"));
            let (mut root, mut note) = (key.to_string(), String::new());
            if !parent.is_empty() {
                let parent_kind = Self::value(&self.xml(&parent)?, "type");
                if parent_kind != "Epic" {
                    root.clone_from(&parent);
                }
                note = format!("(parent {parent} is {parent_kind})");
            }
            let line = format!("{key:<10} {kind:<10} -> {root:<10} {note}\n");
            out.push_str(&line);
        }
        Ok(out)
    }

    fn service_of(&self, named: Option<&str>, root: &str, key: &str) -> Result<String, Failure> {
        if let Some(named) = named {
            return Ok(Filing::safe_segment(named)?.to_string());
        }
        let here = std::env::current_dir().unwrap_or_default();
        let top = self
            .git
            .and_then(|git| git.top_level(&here))
            .and_then(|top| top.file_name().map(|n| n.to_string_lossy().into_owned()));
        let found = top.filter(|name| !name.is_empty()).ok_or_else(|| {
            usage(format!(
                "cannot tell which service {root} belongs to: run it inside the service's repo, or name the repo: {} jira sync {key} <service-repo-name>", Binary::name()
            ))
        })?;
        Filing::safe_segment(&found)?;
        Ok(found)
    }

    pub fn sync(&self, filing: &Filing, key: &str, service: Option<&str>) -> Reply {
        let mut fetched: HashMap<String, String> = HashMap::new();
        let mut get = |wanted: &str| -> Result<String, Failure> {
            if let Some(found) = fetched.get(wanted) {
                return Ok(found.clone());
            }
            let export = self.xml(wanted)?;
            fetched.insert(wanted.to_string(), export.clone());
            Ok(export)
        };
        let export = get(key)?;
        let (mut root, mut epic) = (key.to_string(), String::new());
        let parent = Self::value(&export, "parent");
        if !parent.is_empty() {
            let above = get(&parent)?;
            if Self::value(&above, "type") == "Epic" {
                epic = parent;
            } else {
                root = parent;
                let grand = Self::value(&above, "parent");
                if !grand.is_empty() && Self::value(&get(&grand)?, "type") == "Epic" {
                    epic = grand;
                }
            }
        }
        let service = self.service_of(service, &root, key)?;
        let root_xml = get(&root)?;
        let settings = Settings::of(self.state_dir);
        let listed: Vec<String> = settings
            .watched()
            .iter()
            .map(|repo| repo.repo.name().to_string())
            .collect();
        let our_team = settings.setting("jira_team");
        let our_team = our_team.as_str().unwrap_or("");
        let team = IssueXml::of(&root_xml).team();
        let ours = Filing::is_ours(&listed, &service, &team, our_team);
        let dir = if let Some(found) = filing.existing(&root) {
            found
        } else {
            let base = filing.fresh(&service, ours)?;
            if epic.is_empty() {
                base.join(&root)
            } else {
                base.join(&epic).join(&root)
            }
        };
        if filing.is_external(&dir) {
            eprintln!("{}", Filing::why_external(&service, &root, &team, our_team));
        }
        SafeFile::create_private_dir(filing.dir())
            .map_err(|why| usage(format!("{}: {why}", filing.dir().display())))?;
        if !epic.is_empty()
            && dir
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| *name == *epic)
        {
            Self::write(&dir.with_file_name(format!("{epic}.xml")), &get(&epic)?)?;
        }
        Self::write(&dir.join(format!("{root}.xml")), &root_xml)?;
        for sub in IssueXml::of(&root_xml).item().subtasks() {
            Self::write(&dir.join(format!("{sub}.xml")), &get(&sub)?)?;
        }
        let mut out = format!("\n{}\n", dir.display());
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|why| usage(format!("{}: {why}", dir.display())))?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "xml"))
            .collect();
        files.sort();
        for file in files {
            let text = fs::read_to_string(&file).unwrap_or_default();
            let name = file
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let line = format!(
                "  {name:<12} {:<10} {:<12} {}\n",
                Self::value(&text, "type"),
                Self::value(&text, "status"),
                Self::value(&text, "summary")
            );
            out.push_str(&line);
        }
        if !dir.join("WORK.md").is_file() {
            out.push_str(
                "  (No WORK.md yet. Create one as section 5 of the jira-ticket skill says.)\n",
            );
        }
        Ok(out)
    }

    fn clip(text: &str, most: usize) -> String {
        text.chars().take(most).collect()
    }

    pub fn text(&self, keys: &[&str]) -> Reply {
        let mut out = String::new();
        for key in keys {
            let parsed: TicketKey = key.parse()?;
            let ticket = self
                .board
                .read_ticket(&parsed, TicketScope::Text)
                .map_err(failure)?;
            let description = ticket.description_text();
            let header = format!(
                "===== {} | {} | {}\n",
                ticket.key, ticket.status.name, ticket.summary
            );
            out.push_str(&header);
            let chars = format!(
                "description chars: {}\n",
                description.trim().chars().count()
            );
            out.push_str(&chars);
            out.push_str(&Self::clip(description.trim(), 3000));
            out.push('\n');
            let total = ticket
                .comment_total
                .map_or_else(|| "null".to_string(), |n| n.to_string());
            let comments_line = format!("comments: {total}\n");
            out.push_str(&comments_line);
            for comment in &ticket.comments {
                let reply = comment
                    .parent_id
                    .as_deref()
                    .map(|parent| format!(", reply to {parent}"))
                    .unwrap_or_default();
                let entry = format!(
                    "--- comment {} by {} {}{}\n{}\n",
                    comment.id,
                    comment.author.display_name,
                    comment.created,
                    reply,
                    Self::clip(comment.text().trim(), 2000)
                );
                out.push_str(&entry);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/export.rs"]
mod tests;
