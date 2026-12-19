use crate::cmds::devhome::DevHome;
use crate::cmds::lanemark::LaneMark;
use crate::reader::donegit::git;
use crate::reader::holds::{self, Holds};
use crate::reader::items::{self, Item};
use crate::reader::parts;
use crate::reader::Kept;
use crate::standing::Standing;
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

pub struct Entry {
    pub folder: &'static str,
    pub state: &'static str,
    pub place: Place,
    pub item: Item,
    pub text: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Fate {
    Live,
    Done,
    Cut,
}

#[derive(Default)]
pub struct World {
    pub live: Vec<Entry>,
    pub fates: HashMap<String, (String, Fate)>,
    pub notes: Vec<String>,
    pub repo: PathBuf,
    pub tracked: HashSet<String>,
    pub gone: HashSet<String>,
    pub decisions: Vec<String>,
    pub log: Vec<String>,
    pub holds: Holds,
    pub waits: BTreeMap<String, String>,
    pub standings: BTreeMap<String, Standing>,
}

impl World {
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

pub fn repo_of(tools: &Path) -> Option<PathBuf> {
    std::env::var_os("PR_WATCH_REPO")
        .map(PathBuf::from)
        .or_else(|| tools.parent().map(Path::to_path_buf))
}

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
                .unwrap_or(bold);
            out.push(title.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    out
}

fn read_all(queue: &Path, item: &Item) -> String {
    item.read_md(|rel| fs::read_to_string(queue.join(rel)).ok())
}

fn stray(queue: &Path, sub: &str, notes: &mut Vec<String>) {
    let Ok(names) = fs::read_dir(queue.join(sub)) else {
        return;
    };
    for name in names.filter_map(|e| e.ok()?.file_name().into_string().ok()) {
        if !name.starts_with('.')
            && Path::new(&name).extension().is_none_or(|e| e != "json")
            && !queue.join(sub).join(&name).is_dir()
        {
            notes.push(format!(
                "queue/{sub}/{name}: a file with no .json beside it"
            ));
        }
    }
}

pub fn load(tools: &Path) -> World {
    let (queue, mut kept) = (DevHome::of(tools).join("queue"), Kept::default());
    let (mut live, mut fates, mut notes) = (vec![], HashMap::new(), vec![]);
    let mut listed: HashSet<String> = HashSet::new();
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
                listed.extend(item.text_paths());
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
            listed.extend(item.text_paths());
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
            .filter(|n| {
                Path::new(n).extension().is_some_and(|e| e == "md")
                    && !listed.contains(&format!("items/{n}"))
            })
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
        Err(_) => HashSet::new(),
    };
    let decisions = fs::read_to_string(repo.join("DECISIONS.md"))
        .map(|t| titles_of(&t))
        .unwrap_or_default();
    let state = DevHome::of(tools).join("state");
    let log = fs::read_to_string(state.join("queue.log"))
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default();
    let holds = holds::read(&mut kept, &state);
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
        waits: load_waits(&mut kept, &state),
        standings: load_standings(&state),
    }
}

fn load_waits(kept: &mut Kept, state: &Path) -> BTreeMap<String, String> {
    let waiting = kept
        .json(&state.join("holds.json"))
        .and_then(|j| j.get("waiting").cloned());
    let mut waits: BTreeMap<String, String> = waiting
        .as_ref()
        .and_then(|v| v.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(id, v)| Some((id.clone(), v.as_str()?.to_string())))
        .collect();
    for (folder, lane) in items::lanes() {
        if !LaneMark::pause_here(state, lane).is_empty() {
            waits
                .entry(folder.to_string())
                .or_insert_with(|| "waits at a pause-here mark".into());
        }
    }
    waits
}

fn load_standings(state: &Path) -> BTreeMap<String, Standing> {
    let mut standings = BTreeMap::new();
    let Ok(entries) = fs::read_dir(state) else {
        return standings;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            && stem.starts_with("standing-")
            && !stem.ends_with("-ship")
        {
            if let Some(s) = Standing::read(&path) {
                standings.insert(name, s);
            }
        }
    }
    standings
}
