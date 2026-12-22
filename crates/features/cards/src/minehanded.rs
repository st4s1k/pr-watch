use prw_answers::foldopens::{ChangeOpens, HandedCommand, HandedDone, HandedFile, HandedWhy};
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy};
use crate::mineitems::js_string;

const FILES: &str = " It conflicts in ";
const RUN: &str = " Run exactly: ";
const SHA: usize = 40;

pub(crate) struct HandedBody;

impl HandedBody {
    pub(crate) fn build(pr: &Value, id: &str, now: i64) -> Option<ChangeOpens> {
        let change = list(&pr["handed"])
            .iter()
            .find(|change| js_string(&change["id"]) == id)?;
        let what = text(&change["what"]);
        let (said_words, files, run) = Self::parts(what);
        let paths: Vec<HandedFile> = files
            .iter()
            .map(|path| HandedFile {
                name: prw_types::hostpath::HostPath::name(prw_types::System::Windows, path)
                    .to_string(),
                path: (*path).to_string(),
            })
            .collect();
        let command = run.map(|command| HandedCommand {
            text: Self::short_shas(command),
            title: command.to_string(),
        });
        let why = truthy(&change["why"]).then(|| {
            let link = text(&change["why"]).starts_with("http://")
                || text(&change["why"]).starts_with("https://");
            HandedWhy {
                text: text(&change["why"]).to_string(),
                link,
            }
        });
        let done = truthy(&change["done"]).then(|| HandedDone {
            did: text(&change["done"]["did"]).to_string(),
            pushed: truthy(&change["done"]["pushed"]),
        });
        let open = done.is_none() && !truthy(&change["closed"]) && !truthy(&pr["ticketClaim"]);
        Some(ChangeOpens {
            id: id.to_string(),
            mark_done: open,
            said: said_words,
            files: paths,
            command,
            part: format!("hand {id}"),
            by: text(&change["by"]).to_string(),
            at: said(&change["at"], now),
            why,
            done,
        })
    }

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

#[cfg(test)]
#[path = "tests/minehanded.rs"]
mod tests;
