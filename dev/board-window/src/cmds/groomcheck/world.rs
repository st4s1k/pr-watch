// What the groom's code check reads, once per run: every live item of every lane (queued, parked, later) with the text of
// its files, the ids done, the repo's tracked files and the files git shows deleted, and DECISIONS.md's titles.
use crate::cmds::devhome::DevHome;
use crate::reader::donegit::git;
use crate::reader::holds::{self, Holds};
use crate::reader::items::{self, Item};
use crate::reader::parts;
use crate::reader::Kept;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Queued,
    Parked,
    Later,
}

impl Place {
    pub fn word(self) -> &'static str {
        match self {
            Place::Queued => "queued",
            Place::Parked => "parked",
            Place::Later => "later",
        }
    }
}

/// One live item: where it stands, its fields, the text of its files and its path under dev/queue
pub struct Entry {
    pub folder: &'static str,
    pub state: &'static str,
    pub place: Place,
    pub item: Item,
    pub text: String,
}

/// What an id is: done, or cut; anything else with an id is live
#[derive(Clone, PartialEq, Debug)]
pub enum Fate {
    Live,
    Done,
    Cut,
}

#[derive(Default)]
pub struct World {
    pub live: Vec<Entry>,
    pub fates: HashMap<String, (String, Fate)>, // id -> (title, fate)
    pub notes: Vec<String>, // faults not bound to an item (a file nobody lists, one that cannot be read)
    pub repo: PathBuf,
    pub tracked: HashSet<String>,
    pub gone: HashSet<String>, // files git shows deleted and the repo no longer tracks
    pub decisions: Vec<String>, // each title in bold, as DECISIONS.md writes it
    pub log: Vec<String>,      // the lines of state/queue.log (none when there is no file)
    pub holds: Holds,
    pub waits: BTreeMap<String, String>, // holds.json "waiting" by lane id: the Bugs-first wait, the usage gate's pause
}

impl World {
    /// The needs not met yet: an item's needs by id and part (reader/parts.rs `unmet`), a live item's own text for its parts
    pub fn unmet(&self, needs: &[String]) -> Vec<String> {
        let done = |id: &str| matches!(self.fates.get(id), Some((_, Fate::Done)));
        parts::unmet(needs, done, |id| {
            self.live
                .iter()
                .find(|e| e.item.id == id)
                .map(|e| e.text.clone())
        })
    }
}

/// The repo around the tools folder: PR_WATCH_REPO, else its parent (overlap's rule)
pub fn repo_of(tools: &Path) -> Option<PathBuf> {
    std::env::var_os("PR_WATCH_REPO")
        .map(PathBuf::from)
        .or_else(|| tools.parent().map(Path::to_path_buf))
}

/// DECISIONS.md's titles: the bold words after a line's "- **", across line ends, spaces made single
pub fn titles_of(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        if !l.starts_with("- **") {
            continue;
        }
        let chunk = lines[i..lines.len().min(i + 4)].join(" ");
        if let Some(end) = chunk[4..].find("**") {
            let bold = &chunk[4..4 + end];
            let title = bold
                .strip_prefix('[')
                .and_then(|b| b.rfind("](").map(|i| &b[..i]))
                .unwrap_or(bold); // the index links its titles: [title](decisions/name.md)
            out.push(title.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    out
}

fn read_all(queue: &Path, item: &Item) -> String {
    let steps = item
        .steps
        .iter()
        .filter_map(|s| s.content.as_ref())
        .flatten();
    item.content
        .iter()
        .chain(steps)
        .map(|c| fs::read_to_string(queue.join(c)).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

fn stray(queue: &Path, sub: &str, notes: &mut Vec<String>) {
    let Ok(names) = fs::read_dir(queue.join(sub)) else {
        return;
    };
    for name in names.filter_map(|e| e.ok()?.file_name().into_string().ok()) {
        if !name.starts_with('.')
            && !name.ends_with(".json")
            && !queue.join(sub).join(&name).is_dir()
        {
            notes.push(format!(
                "queue/{sub}/{name}: a file with no .json beside it"
            ));
        }
    }
}

/// Every item of every lane, the done ids and the repo's files; `git` calls that fail leave their set empty and say why in `notes`
pub fn load(tools: &Path) -> World {
    let (queue, mut kept) = (DevHome::of(&tools).join("queue"), Kept::default());
    let (mut live, mut fates, mut notes) = (vec![], HashMap::new(), vec![]);
    let mut listed: HashSet<String> = HashSet::new(); // every items/…md some json lists, live or done
    for (folder, state) in items::lanes() {
        for (place, sub) in [
            (Place::Queued, folder.to_string()),
            (Place::Parked, format!("parked/{folder}")),
            (Place::Later, format!("later/{folder}")),
        ] {
            let got = items::fields_in(&mut kept, &queue, &sub);
            notes.extend(got.bad.iter().map(|b| format!("not read: {b}")));
            stray(&queue, &sub, &mut notes);
            for (item, _, _) in got.rows {
                let fate = if item.cut.is_some() {
                    Fate::Cut
                } else {
                    Fate::Live
                };
                fates.insert(item.id.clone(), (item.title.clone(), fate));
                listed.extend(
                    item.content.iter().cloned().chain(
                        item.steps
                            .iter()
                            .filter_map(|s| s.content.clone())
                            .flatten(),
                    ),
                );
                let text = read_all(&queue, &item);
                live.push(Entry {
                    folder,
                    state,
                    place,
                    item,
                    text,
                });
            }
        }
        let got = items::fields_in(&mut kept, &queue, &format!("done/{folder}"));
        notes.extend(got.bad.iter().map(|b| format!("not read: {b}")));
        for (item, _, _) in got.rows {
            listed.extend(
                item.content.iter().cloned().chain(
                    item.steps
                        .iter()
                        .filter_map(|s| s.content.clone())
                        .flatten(),
                ),
            );
            let fate = if item.cut.is_some() {
                Fate::Cut
            } else {
                Fate::Done
            };
            fates.insert(item.id.clone(), (item.title.clone(), fate));
        }
    }
    if let Ok(names) = fs::read_dir(queue.join("items")) {
        let mut orphans: Vec<String> = names
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".md") && !listed.contains(&format!("items/{n}")))
            .collect();
        orphans.sort();
        notes.extend(
            orphans
                .into_iter()
                .map(|n| format!("queue/items/{n}: no item lists this file")),
        );
    }
    let repo = repo_of(tools).unwrap_or_else(|| tools.to_path_buf());
    let tracked: HashSet<String> = match git(&repo, &["ls-files", "-z"], "git ls-files") {
        Ok(l) => l
            .split('\0')
            .filter(|f| !f.is_empty())
            .map(str::to_string)
            .collect(),
        Err(e) => {
            notes.push(e.to_string());
            HashSet::new()
        }
    };
    let gone = match git(
        &repo,
        &[
            "log",
            "--diff-filter=D",
            "--name-only",
            "--pretty=format:",
            "-M",
        ],
        "git log",
    ) {
        Ok(l) => l
            .lines()
            .filter(|f| !f.is_empty() && !tracked.contains(*f))
            .map(str::to_string)
            .collect(),
        Err(_) => HashSet::new(), // a repo with no commit yet
    };
    let decisions = fs::read_to_string(repo.join("DECISIONS.md"))
        .map(|t| titles_of(&t))
        .unwrap_or_default();
    let state = DevHome::of(&tools).join("state");
    let log = fs::read_to_string(state.join("queue.log"))
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default();
    let holds = holds::read(&mut kept, &state);
    let waiting = kept
        .json(&state.join("holds.json"))
        .and_then(|j| j.get("waiting").cloned());
    let waits = waiting
        .as_ref()
        .and_then(|v| v.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(id, v)| Some((id.clone(), v.as_str()?.to_string())))
        .collect();
    World {
        live,
        fates,
        notes,
        repo,
        tracked,
        gone,
        decisions,
        log,
        holds,
        waits,
    }
}
