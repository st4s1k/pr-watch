//! Which story this session is on: the key it was given, else the checked-out branch's, else the newest local branch's
//! with a story folder; and that folder's WORK.md, exports, story and subtask keys. Also the probe at session start
//! (is this a service repo, and on which story) and the repos beside this one that carry a subtask's key.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use prw_core::action::{Parsed, Ticketboard};
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Reply};
use serde_json::{json, Value};

use crate::facts::Facts;
use crate::real::Real;
use crate::tickets::{Tickets, Xml};
use crate::words::{basename, key_of, keys_in};
use crate::work::Work;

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
    ) -> Result<PathBuf, String> {
        let here = basename(root);
        let shown = tickets.root.display();
        if key.is_empty() {
            return Err(format!("{here} has no tickets folder in {shown}. Type /ticketboard with a ticket key, such as ABC-123."));
        }
        let Some(folder) = tickets.story_folder(key) else {
            return Err(format!(
                "{key} has no story folder in {shown}. Save the export with the jira-ticket skill."
            ));
        };
        let first = folder
            .strip_prefix(&tickets.root)
            .ok()
            .and_then(|below| below.components().next());
        let service = first
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .unwrap_or_default();
        let top = Self::sibling_repo(facts, root, &service).and_then(|repo| facts.root(&repo));
        top.ok_or_else(|| {
            format!("{key} belongs to {service}, and no repo of that name is beside {here}.")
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
        let away = !Self::is_service(facts, tickets_root, &basename(&root));
        if away {
            match Self::story_repo(facts, &root, &tickets, key) {
                Ok(repo) => root = repo,
                Err(why) => {
                    return Err(NotFound {
                        away: Some(true),
                        ..NotFound::because(why)
                    })
                }
            }
        }
        let service = basename(&root);
        let head = facts.head(&root);
        let keys: Vec<String> = if key.is_empty() {
            let local: Vec<String> = facts
                .local(&root)
                .iter()
                .flat_map(|branch| keys_in(branch))
                .collect();
            let mut seen = BTreeSet::new();
            keys_in(&head)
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
                .map(|branch| key_of(branch, keys))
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
            let name = basename(repo);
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
        let service = basename(&root);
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
        let head_keys = keys_in(&head);
        let local: Vec<String> = facts
            .local(&root)
            .iter()
            .flat_map(|branch| keys_in(branch))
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

/// `prw ticketboard probe <folder>`: one JSON line, what the board's session start asks of a folder.
fn probe(state_dir: &StateDir, folder: &str) -> Reply {
    let tickets = prw_jira::tickets_dir(state_dir)?;
    let real = Real::open().map_err(usage)?;
    Ok(format!(
        "{}\n",
        Probe::of(&real, Path::new(folder), &tickets).to_json()
    ))
}

/// Do one word of the reader. The call is parsed in prw-core (`Ticketboard`).
pub fn run(state_dir: &StateDir, said: Parsed<Ticketboard>) -> Reply {
    match said? {
        Ticketboard::Probe(folder) => probe(state_dir, folder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, CWD, TICKETS};

    const AWAY: &str = "/work/acme-architecture";
    const STORY: &str = "/fixture/tickets/acme-invoices/ABC-100";

    fn locate(fake: &Fake, cwd: &str, key: &str) -> Result<Story, NotFound> {
        Story::locate(fake, Path::new(cwd), key, Path::new(TICKETS))
    }

    fn story_key(fake: &Fake, key: &str) -> Option<String> {
        locate(fake, CWD, key).ok().map(|story| story.story_key)
    }

    fn why(fake: &Fake, key: &str) -> String {
        locate(fake, AWAY, key)
            .err()
            .map(|not| not.why)
            .unwrap_or_default()
    }

    fn probe(fake: &Fake, cwd: &str) -> Value {
        Probe::of(fake, Path::new(cwd), Path::new(TICKETS)).to_json()
    }

    #[test]
    fn probe_says_the_service_the_story_and_away() {
        let fake = Fake::new();
        assert_eq!(
            probe(&fake, CWD),
            json!({"service": "acme-invoices", "key": "ABC-102", "branch": "feature/ABC-102", "away": false})
        );
        assert_eq!(
            probe(&fake, "/work/tools"),
            json!({"service": "tools", "key": null, "away": true})
        );
        let mut outside = fake.clone();
        outside.outside_git = true;
        assert_eq!(
            probe(&outside, "/tmp"),
            json!({"service": null, "key": null, "away": false})
        );
    }

    #[test]
    fn a_key_finds_its_story_and_main_takes_the_newest_branch_with_one() {
        let fake = Fake::new();
        assert_eq!(story_key(&fake, "ABC-103").as_deref(), Some("ABC-100")); // a subtask's key: its story
        assert_eq!(story_key(&fake, "ABC-100").as_deref(), Some("ABC-100"));
        assert_eq!(story_key(&fake, "ABC-999"), None);
        let main = fake.with(json!({"head": "main"}), json!({}));
        assert_eq!(story_key(&main, "").as_deref(), Some("ABC-100"));
    }

    #[test]
    fn a_pick_holds_whatever_branch_the_folder_is_on() {
        // two sessions share one folder: the other one's checkout must not undo this one's pick
        for head in ["feature/ABC-102", "feature/ABC-111", "main"] {
            let fake = Fake::new().with(json!({"head": head}), json!({}));
            let story = locate(&fake, CWD, "ABC-110")
                .ok()
                .expect("ABC-110 has a story folder");
            assert_eq!((story.story_key.as_str(), story.pinned), ("ABC-110", true));
        }
    }

    #[test]
    fn nested_folders_are_found() {
        let fake = Fake::new();
        let mut moved = serde_json::Map::new();
        for path in fake.files(Path::new(STORY)) {
            let text = fake.read(&path).unwrap_or_default();
            moved.insert(path.to_string_lossy().into_owned(), Value::Null);
            moved.insert(
                path.to_string_lossy()
                    .replace(STORY, &format!("{TICKETS}/acme-invoices/ABC-90/ABC-100")),
                json!(text),
            );
        }
        let nested = fake.with(json!({}), Value::Object(moved));
        let story = locate(&nested, CWD, "ABC-102")
            .ok()
            .expect("the nested folder is found");
        assert_eq!(story.story_key, "ABC-100");
        assert_eq!(
            story.folder,
            Path::new(TICKETS).join("acme-invoices/ABC-90/ABC-100")
        );
    }

    #[test]
    fn outside_a_service_repo_it_says_why() {
        let fake = Fake::new();
        assert_eq!(why(&fake, ""), "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123.");
        assert_eq!(why(&fake, "ABC-500"), "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill.");
        let alone = fake.with(json!({"siblings": ["acme-platform"]}), json!({}));
        assert_eq!(why(&alone, "ABC-100"), "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture.");
        let story = locate(&fake, AWAY, "ABC-100")
            .ok()
            .expect("the story is read from its own repo");
        assert_eq!(
            (story.away, story.service.as_str(), story.story_key.as_str()),
            (true, "acme-invoices", "ABC-100")
        );
    }
    #[test]
    fn before_a_work_md_the_subtasks_come_from_the_export_and_a_ticket_with_none_is_its_own() {
        let fake = Fake::new();
        let fresh = fake.with(
            json!({}),
            json!({format!("{STORY}/WORK.md"): null, format!("{STORY}/BRIEFING.md"): null}),
        );
        let story = locate(&fresh, CWD, "ABC-100")
            .ok()
            .expect("the export is enough");
        assert!(story.work.is_none());
        let titles: Vec<(&str, &str)> = story
            .rows
            .iter()
            .map(|r| (r["subtask"].as_str(), r["title"].as_str()))
            .collect();
        assert_eq!(
            titles,
            [
                (
                    "ABC-101",
                    "[BE] Schema dry-run and optional revision in InvoiceIssued"
                ),
                ("ABC-102", "[BE] Publish revision from invoices.revision"),
                ("ABC-103", "[BE] Tests: revision reporting and non-ordering"),
            ]
        );
        assert_eq!(
            (story.story_key.as_str(), story.sx.kind.as_str()),
            ("ABC-100", "Story")
        );
        // ABC-140 has no subtasks and no WORK.md: it is its own one subtask
        let alone = locate(&fake, CWD, "ABC-140")
            .ok()
            .expect("ABC-140 has an export");
        assert_eq!(alone.subs_keys, ["ABC-140"]);
    }

    #[test]
    fn the_repos_beside_this_one_that_carry_a_subtasks_key() {
        let fake = Fake::new();
        let keys = ["ABC-101".to_string(), "ABC-102".to_string()];
        let found = Story::found_in(&fake, Path::new(CWD), &keys);
        assert_eq!(found["ABC-101"], [Path::new("/work/acme-platform")]);
        assert!(!found.contains_key("ABC-102")); // only this repo carries it
        assert_eq!(
            Story::sibling_repo(&fake, Path::new(CWD), "platform"),
            Some(PathBuf::from("/work/acme-platform"))
        );
    }
}
