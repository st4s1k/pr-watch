// `prw-dev run overlap <item id | title start>`: each other queued or later item, in any lane, that names a file the item names,
// with the shared files. A name is a word of the item's json or its content files that is a file git tracks in the repo
// (the dev chat folds the overlapping items by hand at queue time; the runner builds each as it is).
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::donegit::git;
use crate::reader::{items, Kept};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: prw-dev run overlap <item id | title start>";

/// One queued or later item: its lane, id, title and the text that names its files
struct Queued {
    lane: &'static str,
    later: bool,
    id: String,
    title: String,
    text: String,
}

/// The files a text names that `tracked` holds: a word (letters, digits, `_ . / -`) with its closing `.` and leading `./`
/// off; a tools item tries `dev/<word>` first, any other lane the bare word first
pub(super) fn files(text: &str, lane: &str, tracked: &HashSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for word in
        text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')))
    {
        let word = word.trim_end_matches('.');
        let word = word.strip_prefix("./").unwrap_or(word);
        if word.is_empty() || word.starts_with('/') || word.contains("..") {
            continue;
        }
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

/// Every queued item of every lane, then every later one (never parked or done), and the lines of the files that could not be read
fn queued(tools: &Path) -> (Vec<Queued>, Vec<String>) {
    let (queue, mut kept) = (DevHome::of(&tools).join("queue"), Kept::default());
    let (mut out, mut bad) = (vec![], vec![]);
    let queued_first = [false, true].into_iter().flat_map(|later| {
        items::lanes()
            .into_iter()
            .map(move |(lane, _)| (lane, later))
    });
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
            let steps = item
                .steps
                .iter()
                .filter_map(|s| s.content.as_ref())
                .flatten();
            for c in item.content.iter().chain(steps) {
                text.push('\n');
                text.push_str(&fs::read_to_string(queue.join(c)).unwrap_or_default());
            }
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
    let listed = git(&repo, &["ls-files", "-z"], "git ls-files")?;
    let tracked: HashSet<String> = listed
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(str::to_string)
        .collect();
    let (all, bad) = queued(tools);
    let notread = |lines: &[String]| {
        lines
            .iter()
            .map(|b| format!("\nnot read: {b}"))
            .collect::<String>()
    };
    let named: Vec<&Queued> = match all
        .iter()
        .filter(|q| !q.later)
        .find(|q| q.id == *arg || q.title == *arg)
    {
        Some(q) => vec![q], // an id or a whole title is exact
        None => all
            .iter()
            .filter(|q| !q.later && q.title.starts_with(arg.as_str()))
            .collect(),
    };
    let me = match named.as_slice() {
        [] => {
            return Err(Error::Refused(format!(
                "overlap: no queued item {arg}{}",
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
