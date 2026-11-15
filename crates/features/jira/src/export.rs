//! The issue exports: `fetch` (one issue as XML), `root` (the work root of each), `sync` (a ticket, its parent and its
//! subtasks filed in the tickets folder) and `text` (the description and comments through the REST API).
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::config::Settings;

use prw_core::git::Git;
use prw_core::jira::{adf, Jira};
use prw_core::wire::{usage, Failure, Reply};

use crate::{failure, Filing, IssueXml, Word};

/// The issue exports of one `prw jira` call: its Jira login and the call.
pub(crate) struct Export<'a> {
    word: &'a Word<'a>,
    jira: Jira,
}

impl<'a> Export<'a> {
    pub(crate) fn open(word: &'a Word<'a>) -> Result<Self, Failure> {
        Ok(Self {
            word,
            jira: word.open()?,
        })
    }

    /// The issue's XML export, checked to be the issue's.
    fn xml(&self, key: &str) -> Result<String, Failure> {
        let text = self
            .jira
            .text(
                &format!("/si/jira.issueviews:issue-xml/{key}/{key}.xml"),
                "application/xml",
            )
            .map_err(failure)?;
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
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)
                .map_err(|why| usage(format!("{}: {why}", folder.display())))?;
        }
        fs::write(file, text).map_err(|why| usage(format!("{}: {why}", file.display())))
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

    /// `<KEY> <type> -> <ROOT> (parent <P> is <type>)`: a sub-task's root is its story, any other issue is its own.
    pub fn root(&self, keys: &[&str]) -> Reply {
        let mut out = String::new();
        for key in keys {
            let export = self.xml(key)?;
            let (kind, parent) = (Self::value(&export, "type"), Self::value(&export, "parent"));
            let (mut root, mut note) = (key.to_string(), String::new());
            if !parent.is_empty() {
                let parent_kind = Self::value(&self.xml(&parent)?, "type");
                if parent_kind != "Epic" {
                    root = parent.clone();
                }
                note = format!("(parent {parent} is {parent_kind})");
            }
            out.push_str(&format!("{key:<10} {kind:<10} -> {root:<10} {note}\n"));
        }
        Ok(out)
    }

    /// The service the work lands in: the one named, else the repo the call stands in.
    fn service_of(named: Option<&str>, root: &str, key: &str) -> Result<String, Failure> {
        if let Some(named) = named {
            return Ok(named.to_string());
        }
        let here = std::env::current_dir().unwrap_or_default();
        let top = Git::find()
            .ok()
            .and_then(|git| git.run(&here, &["rev-parse", "--show-toplevel"]).ok())
            .and_then(|top| {
                Path::new(&top)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            });
        top.filter(|name| !name.is_empty()).ok_or_else(|| {
            usage(format!(
                "cannot tell which service {root} belongs to: run it inside the service's repo, or name the repo: prw jira sync {key} <service-repo-name>"
            ))
        })
    }

    /// A ticket, its parent and its subtasks into `<tickets_dir>/<service>/<EPIC>/<ROOT>/`. A service on the team's list is
    /// ours; any other is ours when the story's own Team is our team (the epic's never decides); the rest goes under
    /// `_external/<service>/`. The story folder that exists is reused, and a line on stderr says why it is under `_external/`.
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
        let service = Self::service_of(service, &root, key)?;
        let root_xml = get(&root)?;
        let settings = Settings::of(self.word.state_dir());
        let listed: Vec<String> = settings
            .watched()
            .iter()
            .map(|repo| repo.repo.rsplit('/').next().unwrap_or("").to_string())
            .collect();
        let our_team = settings.setting("jira_team");
        let our_team = our_team.as_str().unwrap_or("");
        let team = IssueXml::of(&root_xml).team();
        let ours = Filing::is_ours(&listed, &service, &team, our_team);
        let dir = match filing.existing(&root) {
            Some(found) => found,
            None => {
                let base = filing.fresh(&service, ours);
                if epic.is_empty() {
                    base.join(&root)
                } else {
                    base.join(&epic).join(&root)
                }
            }
        };
        if filing.is_external(&dir) {
            eprintln!("{}", Filing::why_external(&service, &root, &team, our_team));
        }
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
            out.push_str(&format!(
                "  {name:<12} {:<10} {:<12} {}\n",
                Self::value(&text, "type"),
                Self::value(&text, "status"),
                Self::value(&text, "summary")
            ));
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

    /// The description and comments of each issue, through the REST API.
    pub fn text(&self, keys: &[&str]) -> Reply {
        let mut out = String::new();
        for key in keys {
            let issue = self
                .jira
                .get(&format!(
                    "/rest/api/3/issue/{key}?fields=summary,description,comment,status"
                ))
                .map_err(failure)?;
            let fields = &issue["fields"];
            let description = adf::plain(&fields["description"]);
            out.push_str(&format!(
                "===== {} | {} | {}\n",
                issue["key"].as_str().unwrap_or(key),
                fields["status"]["name"].as_str().unwrap_or(""),
                fields["summary"].as_str().unwrap_or("")
            ));
            out.push_str(&format!(
                "description chars: {}\n",
                description.trim().chars().count()
            ));
            out.push_str(&format!("{}\n", Self::clip(description.trim(), 3000)));
            out.push_str(&format!("comments: {}\n", fields["comment"]["total"]));
            for comment in fields["comment"]["comments"]
                .as_array()
                .into_iter()
                .flatten()
            {
                let reply = crate::parent_of(comment)
                    .map(|parent| format!(", reply to {parent}"))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "--- comment {} by {} {}{}\n{}\n",
                    comment["id"].as_str().unwrap_or(""),
                    comment["author"]["displayName"].as_str().unwrap_or(""),
                    comment["created"].as_str().unwrap_or(""),
                    reply,
                    Self::clip(adf::plain(&comment["body"]).trim(), 2000)
                ));
            }
        }
        Ok(out)
    }
}
