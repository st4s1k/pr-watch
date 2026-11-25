//! Which story this session is on: the key it was given, else the checked-out branch's, else the newest local branch's
//! with a story folder; and that folder's WORK.md, exports, story and subtask keys. Also the probe at session start
//! (is this a service repo, and on which story) and the repos beside this one that carry a subtask's key.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::answer;
use crate::call::Call;
use crate::config::Config;
use crate::facts::Facts;
use crate::jira;
use crate::jirasync;
use crate::moves;
use crate::names;
use crate::pace;
use crate::peers;
use crate::real::Real;
use crate::tickets::{Tickets, Xml};
use crate::words::Words;
use crate::work::Work;
use crate::Error;

pub struct Story {
    pub root: PathBuf,
    pub service: String,
    pub head: String,
    pub pinned: bool,
    pub folder: PathBuf,
    pub used: String,
    pub tickets: Tickets,
    pub work_path: PathBuf,
    pub work_text: String,
    pub work: Option<Work>,
    pub xmls: BTreeMap<String, Xml>,
    pub story_key: String,
    pub sx: Xml,
    pub rows: Vec<BTreeMap<String, String>>,
    pub order: Vec<String>,
    pub subs_keys: Vec<String>,
    pub away: bool,
    /// The session's own repo: the root, or the one it was read from when away.
    pub own: PathBuf,
}

/// Why no story was found, and what was learned on the way.
pub struct NotFound {
    pub why: String,
    pub service: Option<String>,
    pub root: Option<PathBuf>,
    pub head: Option<String>,
    pub tickets: Option<Box<Tickets>>,
    pub away: Option<bool>,
}

impl NotFound {
    fn because(why: String) -> NotFound {
        NotFound {
            why,
            service: None,
            root: None,
            head: None,
            tickets: None,
            away: None,
        }
    }
}

impl Story {
    /// A service repo: its name has a folder under the tickets folder.
    fn is_service(facts: &dyn Facts, tickets_root: &Path, name: &str) -> bool {
        facts.list(&tickets_root.join(name)).is_some()
    }

    /// Outside a service repo (the architecture repo, say): the repo of the story `key`, the one beside this one that
    /// its story folder's first folder names (tickets/<service>/...); else why there is none.
    fn story_repo(
        facts: &dyn Facts,
        root: &Path,
        tickets: &Tickets,
        key: &str,
    ) -> Result<PathBuf, Error> {
        let here = Words::basename(root);
        let shown = tickets.root.display();
        if key.is_empty() {
            return Err(Error::NoTicketsFolder {
                here,
                shown: shown.to_string(),
            });
        }
        let Some(folder) = tickets.story_folder(key) else {
            return Err(Error::NoStoryFolder {
                key: key.to_string(),
                shown: shown.to_string(),
            });
        };
        let first = folder
            .strip_prefix(&tickets.root)
            .ok()
            .and_then(|below| below.components().next());
        let service = first
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .unwrap_or_default();
        let top = Self::sibling_repo(facts, root, &service).and_then(|repo| facts.root(&repo));
        top.ok_or_else(|| Error::NoRepoBeside {
            key: key.to_string(),
            service,
            here,
        })
    }

    /// The story of `key` (a story or a subtask), else of the checked-out branch, else of the newest local branch with
    /// one. A picked key holds until the next pick: sessions sharing one folder switch its branch, so a checkout may be
    /// another session's.
    pub fn locate(
        facts: &dyn Facts,
        cwd: &Path,
        key: &str,
        tickets_root: &Path,
    ) -> Result<Story, NotFound> {
        let Some(mut root) = facts.root(cwd) else {
            return Err(NotFound::because(format!(
                "{} is not a git repository. Open the board in a service repo.",
                cwd.display()
            )));
        };
        let own = root.clone();
        let tickets = Tickets::read(facts, tickets_root);
        let away = !Self::is_service(facts, tickets_root, &Words::basename(&root));
        if away {
            match Self::story_repo(facts, &root, &tickets, key) {
                Ok(repo) => root = repo,
                Err(why) => {
                    return Err(NotFound {
                        away: Some(true),
                        ..NotFound::because(why.to_string())
                    })
                }
            }
        }
        let service = Words::basename(&root);
        let head = facts.head(&root);
        let keys: Vec<String> = if key.is_empty() {
            let local: Vec<String> = facts
                .local(&root)
                .iter()
                .flat_map(|branch| Words::keys_in(branch))
                .collect();
            let mut seen = BTreeSet::new();
            Words::keys_in(&head)
                .into_iter()
                .chain(local)
                .filter(|k| seen.insert(k.clone()))
                .collect()
        } else {
            vec![key.to_string()]
        };
        let Some((folder, used)) = keys
            .iter()
            .find_map(|k| tickets.story_folder(k).map(|folder| (folder, k.clone())))
        else {
            let why = match keys.len() {
                0 => "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key.".to_string(),
                n => format!(
                    "{} {} no story folder in {}. Save the export with the jira-ticket skill.",
                    keys[..n.min(3)].join(", "),
                    if n > 1 { "have" } else { "has" },
                    tickets.root.display()
                ),
            };
            return Err(NotFound {
                why,
                service: Some(service),
                root: Some(root),
                head: Some(head),
                tickets: Some(Box::new(tickets)),
                away: None,
            });
        };
        let work_path = folder.join("WORK.md");
        let work_text = facts.read(&work_path).unwrap_or_default();
        let work = (!work_text.is_empty()).then(|| Work::parse(&work_text));
        let mut names: Vec<&String> = tickets
            .files
            .get(&folder)
            .into_iter()
            .flatten()
            .filter(|n| n.ends_with(".xml"))
            .collect();
        names.sort();
        let read: Vec<Xml> = names
            .iter()
            .filter_map(|name| Xml::read(facts.read(&folder.join(name)).as_deref()))
            .filter(|x| !x.key.is_empty())
            .collect();
        let parent = read
            .iter()
            .find(|x| !x.subtasks.is_empty())
            .map(|x| x.key.clone());
        let xmls: BTreeMap<String, Xml> = read.into_iter().map(|x| (x.key.clone(), x)).collect();
        let of_used = xmls
            .get(&used)
            .filter(|x| x.kind.to_lowercase().starts_with("sub"))
            .map_or(used.clone(), |x| x.parent.clone());
        let story_key = work
            .as_ref()
            .map(|w| w.key.clone())
            .filter(|k| !k.is_empty())
            .or(parent)
            .unwrap_or(of_used);
        let sx = xmls.get(&story_key).cloned().unwrap_or_default();
        let table: Vec<BTreeMap<String, String>> =
            match work.as_ref().filter(|w| !w.table.is_empty()) {
                Some(w) => w.table.clone(),
                None => sx
                    .subtasks
                    .iter()
                    .map(|k| Self::row(k, xmls.get(k).map_or("", |x| x.summary.as_str())))
                    .collect(),
            };
        // A ticket with no subtasks (a task, a bug) is its own one subtask: its branch, PRs and ACs are that row's
        let rows = if table.is_empty() {
            vec![Self::row(&story_key, "")]
        } else {
            table
        };
        let order = work.as_ref().map(|w| w.order.clone()).unwrap_or_default();
        let listed: Vec<String> = rows
            .iter()
            .map(|r| r.get("subtask").cloned().unwrap_or_default())
            .collect();
        let subs_keys = order
            .iter()
            .filter(|k| listed.contains(k))
            .chain(listed.iter().filter(|k| !order.contains(k)))
            .cloned()
            .collect();
        Ok(Story {
            root,
            service,
            head,
            pinned: !key.is_empty(),
            folder,
            used,
            tickets,
            work_path,
            work_text,
            work,
            xmls,
            story_key,
            sx,
            rows,
            order,
            subs_keys,
            away,
            own,
        })
    }

    fn row(subtask: &str, title: &str) -> BTreeMap<String, String> {
        BTreeMap::from([
            ("subtask".to_string(), subtask.to_string()),
            ("title".to_string(), title.to_string()),
        ])
    }

    /// The repos beside this one with a branch carrying one of `keys`, by key.
    pub fn found_in(
        facts: &dyn Facts,
        root: &Path,
        keys: &[String],
    ) -> BTreeMap<String, Vec<PathBuf>> {
        let mut out: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for repo in facts.siblings(root).into_iter().filter(|repo| repo != root) {
            let found: BTreeSet<String> = facts
                .key_branches(&repo, keys)
                .iter()
                .map(|branch| Words::key_of(branch, keys))
                .collect();
            for key in found {
                out.entry(key).or_default().push(repo.clone());
            }
        }
        out
    }

    /// A repo beside this one named `alias`, or ending in `-alias` (a platform repo next to a service repo).
    pub fn sibling_repo(facts: &dyn Facts, root: &Path, alias: &str) -> Option<PathBuf> {
        facts.siblings(root).into_iter().find(|repo| {
            let name = Words::basename(repo);
            name == alias || name.ends_with(&format!("-{alias}"))
        })
    }
}

/// At session start: the folder's repo, whether it is a service repo (away when not), and the story of its
/// checked-out branch if it has one.
pub struct Probe {
    pub service: Option<String>,
    pub key: Option<String>,
    pub branch: Option<String>,
    pub away: bool,
}

impl Probe {
    pub fn of(facts: &dyn Facts, cwd: &Path, tickets_root: &Path) -> Probe {
        let Some(root) = facts.root(cwd) else {
            return Probe {
                service: None,
                key: None,
                branch: None,
                away: false,
            };
        };
        let service = Words::basename(&root);
        if !Story::is_service(facts, tickets_root, &service) {
            return Probe {
                service: Some(service),
                key: None,
                branch: None,
                away: true,
            };
        }
        let head = facts.head(&root);
        let tickets = Tickets::read(facts, tickets_root);
        let head_keys = Words::keys_in(&head);
        let local: Vec<String> = facts
            .local(&root)
            .iter()
            .flat_map(|branch| Words::keys_in(branch))
            .collect();
        let with_story = head_keys
            .iter()
            .chain(&local)
            .find(|k| tickets.story_folder(k).is_some());
        let key = with_story.filter(|k| head_keys.contains(k)).cloned();
        Probe {
            service: Some(service),
            key,
            branch: Some(head),
            away: false,
        }
    }

    /// The answer as one JSON object: no `branch` outside a service repo.
    pub fn to_json(&self) -> Value {
        let mut said = json!({"service": self.service, "key": self.key, "away": self.away});
        if let Some(branch) = &self.branch {
            said["branch"] = json!(branch);
        }
        said
    }
}

/// `ticketboard probe <folder>`: one JSON line, what the board's session start asks of a folder.
fn probe(config: &Config, folder: &str) -> Result<String, Error> {
    let real = Real::open(config)?;
    let said = Probe::of(&real, Path::new(folder), &config.tickets_dir).to_json();
    Ok(format!("{said}\n"))
}

/// Do one word of the reader.
pub fn run(config: &Config, call: Call) -> Result<String, Error> {
    match call {
        Call::Probe(folder) => probe(config, &folder),
        Call::Jira { folder, ask } => jira::word(config, &folder, &ask),
        Call::JiraProbe { folder, ask } => jirasync::word(config, &folder, &ask),
        Call::Board { folder, ask } => answer::word(config, &folder, &ask),
        Call::Moves { ask } => moves::word(&ask),
        Call::Pace { ask } => pace::word(&ask),
        Call::Name { ask } => names::word(&ask),
        Call::Peer { ask } => peers::word(&ask),
    }
}

#[cfg(test)]
#[path = "tests/locate.rs"]
mod tests;
