use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::donegit::git;
use crate::reader::{items, Kept};
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: prw-dev run overlap <item id | title start>";

struct Queued {
    lane: &'static str,
    later: bool,
    id: String,
    title: String,
    text: String,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')))
        .filter_map(|word| {
            let word = word.trim_end_matches('.');
            let word = word.strip_prefix("./").unwrap_or(word);
            let skip = word.is_empty() || word.starts_with('/') || word.contains("..");
            (!skip).then_some(word)
        })
}

pub(super) fn tracked(repo: &Path) -> Result<HashSet<String>, Error> {
    let listed = git(repo, &["ls-files", "-z"], "git ls-files")?;
    Ok(listed
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(str::to_string)
        .collect())
}

pub(super) fn files(text: &str, lane: &str, tracked: &HashSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for word in words(text) {
        let (bare, under) = (word.to_string(), format!("dev/{word}"));
        let tries = if lane == "tools" {
            [under, bare]
        } else {
            [bare, under]
        };
        if let Some(found) = tries.into_iter().find(|t| tracked.contains(t)) {
            out.insert(found);
        }
    }
    out
}

pub(super) fn short_paths(text: &str, tracked: &HashSet<String>) -> Vec<(String, Vec<String>)> {
    let mut seen = HashSet::new();
    words(text)
        .filter(|word| word.contains(['.', '/']) && seen.insert(*word))
        .filter_map(|word| {
            let end = format!("/{word}");
            let mut found: Vec<String> = tracked
                .iter()
                .filter(|f| f.ends_with(&end))
                .cloned()
                .collect();
            found.sort();
            found.truncate(5);
            (!found.is_empty()).then(|| (word.to_string(), found))
        })
        .collect()
}

fn queued(tools: &Path) -> (Vec<Queued>, Vec<String>) {
    let (queue, mut kept) = (DevHome::of(tools).join("queue"), Kept::default());
    let (mut out, mut bad) = (vec![], vec![]);
    let queued_first = [false, true]
        .into_iter()
        .flat_map(|later| items::lanes().map(move |(lane, _)| (lane, later)));
    for (lane, later) in queued_first {
        let sub = if later {
            format!("later/{lane}")
        } else {
            lane.to_string()
        };
        let listed = items::fields_in(&mut kept, &queue, &sub);
        bad.extend(listed.bad);
        for (item, _, path) in listed.rows {
            let mut text = fs::read_to_string(&path).unwrap_or_default();
            text.push('\n');
            text.push_str(&item.read_md(|rel| fs::read_to_string(queue.join(rel)).ok()));
            out.push(Queued {
                lane,
                later,
                id: item.id,
                title: item.title,
                text,
            });
        }
    }
    (out, bad)
}

pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
    let [arg] = args else {
        return Err(Error::Usage(USAGE.into()));
    };
    let repo = std::env::var_os("PR_WATCH_REPO")
        .map(PathBuf::from)
        .or_else(|| tools.parent().map(Path::to_path_buf));
    let repo =
        repo.ok_or_else(|| Error::Refused("overlap: no repo folder (set PR_WATCH_REPO)".into()))?;
    let tracked = tracked(&repo)?;
    let (all, bad) = queued(tools);
    let notread = |lines: &[String]| {
        lines.iter().fold(String::new(), |mut out, b| {
            let _ = write!(out, "\nnot read: {b}");
            out
        })
    };
    let prefixed = format!("item-{arg}");
    let open = || all.iter().filter(|q| !q.later);
    let named: Vec<&Queued> = match open()
        .find(|q| q.id == *arg)
        .or_else(|| open().find(|q| q.id == prefixed))
        .or_else(|| open().find(|q| q.title == *arg))
    {
        Some(q) => vec![q],
        None => open()
            .filter(|q| q.title.starts_with(arg.as_str()))
            .collect(),
    };
    let me = match named.as_slice() {
        [] => {
            return Err(Error::Refused(format!(
                "overlap: no item named {arg}{}",
                notread(&bad)
            )))
        }
        [one] => *one,
        many => {
            return Err(Error::Refused(format!(
                "overlap: {arg} names {} items: {}",
                many.len(),
                many.iter()
                    .map(|q| q.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )))
        }
    };
    let mine = files(&me.text, me.lane, &tracked);
    let mut lines: Vec<String> = vec![];
    if mine.is_empty() {
        lines.push(format!("{} names no file in the repo", me.id));
    } else {
        for q in all
            .iter()
            .filter(|q| !(q.lane == me.lane && q.id == me.id && !q.later))
        {
            let shared: Vec<String> = files(&q.text, q.lane, &tracked)
                .intersection(&mine)
                .cloned()
                .collect();
            if !shared.is_empty() {
                let mark = if q.later { " later" } else { "" };
                lines.push(format!(
                    "{}/{}{mark} ({}): {}",
                    q.lane,
                    q.id,
                    q.title,
                    shared.join(", ")
                ));
            }
        }
        if lines.is_empty() {
            lines.push("no queued item names the same files".into());
        }
    }
    Ok(lines.join("\n") + &notread(&bad))
}
