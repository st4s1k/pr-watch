//! A tool call said in a few words, for the card: "editing OutboxPurgeJob.java", "reading the code", "running tests". A
//! table, one row per kind of call, the first row that holds speaks; the rows are `words_of` of the old app
//! (bin/devsession/sessiondoing.py), and a build or a test run is one the guard's build list knows. No row holds: no
//! words, and the card shows nothing of the call, never its command or its path.
use std::path::Path;

use prw_guard::starts_build;
use serde_json::Value;

/// One tool call as the table reads it.
pub(crate) struct Call<'a> {
    tool: &'a str,
    command: &'a str,
    file: &'a str,
    /// What an agent was asked: its description, else its prompt.
    what: &'a str,
}

type Holds = fn(&Call) -> bool;

/// (the tools, a test of the call or none, its words: `{name}` is the file's name, `{what}` what the agent was asked)
const ROWS: [(&[&str], Option<Holds>, &str); 7] = [
    (
        &["Bash"],
        Some(|call: &Call| call.waits_for_a_slot()),
        "waits for a build slot",
    ),
    (&["Bash"], Some(|call: &Call| call.pushes()), "pushing"),
    (&["Bash"], Some(|call: &Call| call.rebases()), "rebasing"),
    (&["Bash"], Some(|call: &Call| call.tests()), "running tests"),
    (
        &["Edit", "Write", "MultiEdit", "NotebookEdit"],
        None,
        "editing {name}",
    ),
    (&["Read", "Grep", "Glob"], None, "reading the code"),
    (
        &["Agent", "Task"],
        Some(|call: &Call| call.asked()),
        "waiting for a helper: {what}",
    ),
];

impl Call<'_> {
    /// `NAME=value`: a variable set before a command.
    fn is_assignment(word: &str) -> bool {
        word.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    }

    /// The commands of a command line, each without the variables set before it.
    fn parts(command: &str) -> impl Iterator<Item = Vec<&str>> {
        command
            .split(['&', ';', '|', '\n'])
            .map(|part| {
                let mut words: Vec<&str> = part.split_whitespace().collect();
                let before = words
                    .iter()
                    .take_while(|word| Call::is_assignment(word))
                    .count();
                words.drain(..before.min(words.len().saturating_sub(1)));
                words
            })
            .filter(|words| !words.is_empty())
    }

    /// The word after `git` and its `-C <folder>` and `-c <setting>`, when the command is git's.
    fn git_word<'a>(words: &[&'a str]) -> Option<&'a str> {
        let mut rest = words.strip_prefix(&["git"])?;
        while let ["-C" | "-c", _, tail @ ..] = rest {
            rest = tail;
        }
        rest.first().copied()
    }

    fn any_part(&self, holds: impl Fn(&[&str]) -> bool) -> bool {
        Self::parts(self.command).any(|words| holds(&words))
    }

    fn waits_for_a_slot(&self) -> bool {
        self.any_part(|words| words.iter().any(|word| word.contains("buildwait.py")))
    }

    fn pushes(&self) -> bool {
        self.any_part(|words| Call::git_word(words) == Some("push"))
    }

    fn rebases(&self) -> bool {
        self.any_part(|words| Call::git_word(words) == Some("rebase"))
    }

    fn tests(&self) -> bool {
        self.any_part(|words| {
            let (program, args) = words.split_first().expect("a part has a word");
            let name = if program.starts_with("./") {
                program
            } else {
                program.rsplit('/').next().unwrap_or(program)
            };
            starts_build(name, args)
        })
    }

    fn asked(&self) -> bool {
        !self.what.is_empty()
    }

    /// The words of the tool call `tool` made with `input`; empty when no row holds.
    pub fn words_of(tool: &str, input: &Value) -> String {
        let text = |names: &[&str]| {
            names
                .iter()
                .find_map(|name| input[*name].as_str().filter(|text| !text.is_empty()))
                .unwrap_or_default()
        };
        let call = Call {
            tool,
            command: text(&["command"]),
            file: text(&["file_path", "notebook_path", "path"]),
            what: text(&["description", "prompt"]),
        };
        let name = Path::new(call.file)
            .file_name()
            .and_then(|name| name.to_str());
        ROWS.iter()
            .find(|(tools, holds, _)| {
                tools.contains(&call.tool) && holds.is_none_or(|holds| holds(&call))
            })
            .map(|(.., words)| {
                words
                    .replace("{name}", name.unwrap_or("a file"))
                    .replace("{what}", call.what)
            })
            .unwrap_or_default()
    }
}
