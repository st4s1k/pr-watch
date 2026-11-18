//! What a handed change's row of an opened My PRs card opens to, worked out as data. Solve's text is "<what to do> It
//! conflicts in <paths>. <notes> Run exactly: <command>": on the card the paths are names in a fold (the path on hover),
//! the command is on its own line with its shas short (the full one on hover), and the hand's full text stays for the
//! session. Any other change is shown as it is. The template (`mine_body.html`) writes it out, as the page's
//! `handedWhatUi` and `mineGroups`' `handed` did. A done change has no row in the Not ready fold: its line, with what was
//! done, is the Settled fold's.
use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy};
use crate::mineitems::js_string;

const FILES: &str = " It conflicts in ";
const RUN: &str = " Run exactly: ";
/// The length of a full commit sha.
const SHA: usize = 40;

/// The row of a handed change of an opened My PRs card.
pub(crate) struct HandedBody;

impl HandedBody {
    /// What a handed change's row opens to; `kept` gives what you left kept by its key ("orders#12 hand h1").
    pub(crate) fn json(
        pr: &Value,
        key: &str,
        id: &str,
        now: i64,
        kept: &dyn Fn(&str) -> Option<Value>,
    ) -> Value {
        let Some(change) = list(&pr["handed"])
            .iter()
            .find(|change| js_string(&change["id"]) == id)
        else {
            return Value::Null;
        };
        let what = text(&change["what"]);
        let (said_words, files, run) = Self::parts(what);
        let part = format!("hand {id}");
        let open = kept(&format!("{key} {part}")).is_some_and(|said| truthy(&said));
        let paths: Vec<Value> = files
            .iter()
            .map(|path| json!({"name": path.rsplit('/').next().unwrap_or(path), "path": path}))
            .collect();
        let command =
            run.map(|command| json!({"text": Self::short_shas(command), "title": command}));
        let why = truthy(&change["why"]).then(|| {
            let link = text(&change["why"]).starts_with("http://")
                || text(&change["why"]).starts_with("https://");
            json!({"text": text(&change["why"]), "link": link})
        });
        let done = truthy(&change["done"]).then(|| {
            json!({"did": text(&change["done"]["did"]), "pushed": truthy(&change["done"]["pushed"])})
        });
        json!({
            "kind": "change", "said": said_words, "files": paths, "command": command, "part": part, "open": open,
            "by": text(&change["by"]), "at": said(&change["at"], now), "why": why, "done": done,
        })
    }

    /// The words with the files and the command taken out, the files' paths, the command.
    fn parts(what: &str) -> (String, Vec<&str>, Option<&str>) {
        let run = what
            .find(RUN)
            .map(|at| (at, &what[at + RUN.len()..]))
            .filter(|(_, command)| !command.is_empty() && !command.contains('\n'));
        let words = run.map_or(what, |(at, _)| &what[..at]);
        let Some((from, to, files)) = Self::named_files(words) else {
            return (
                words.to_string(),
                Vec::new(),
                run.map(|(_, command)| command),
            );
        };
        let said = format!("{}{}", &words[..from], &words[to..]);
        (said, files, run.map(|(_, command)| command))
    }

    /// " It conflicts in a, b." as its place in `words` and its paths.
    fn named_files(words: &str) -> Option<(usize, usize, Vec<&str>)> {
        let from = words.find(FILES)?;
        let start = from + FILES.len();
        let (mut paths, mut at) = (Vec::new(), start);
        loop {
            let end = words[at..]
                .find(char::is_whitespace)
                .map_or(words.len(), |n| at + n);
            let token = &words[at..end];
            if let Some(path) = token.strip_suffix('.').filter(|path| !path.is_empty()) {
                paths.push(path);
                return Some((from, end, paths));
            }
            let path = token.strip_suffix(',').filter(|path| !path.is_empty())?;
            paths.push(path);
            at = end + 1;
            if !words[end..].starts_with(' ') || at >= words.len() {
                return None;
            }
        }
    }

    /// The command with each full sha cut to seven characters.
    fn short_shas(command: &str) -> String {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut out = String::new();
        let mut run = String::new();
        for c in command.chars().chain(std::iter::once('\n')) {
            if word(c) {
                run.push(c);
                continue;
            }
            let sha = run.len() == SHA && run.chars().all(|d| matches!(d, '0'..='9' | 'a'..='f'));
            out.push_str(if sha { &run[..7] } else { &run });
            run.clear();
            out.push(c);
        }
        out.pop();
        out
    }
}
