//! What the board is asked, as the program's words: `ticketboard probe <folder>`, `jira <folder> <ask>`,
//! `jira-probe <folder> <ask>`, `board <folder> <ask>`, `moves <folder> <ask>`, `pace <folder> <ask>`,
//! `name <folder> <ask>` and `peer <folder> <ask>`. An ask is one JSON argument, so the plugin writes no file.
use crate::Error;

pub const USAGE: &str = "ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask> | board <folder> <ask> | moves <folder> <ask> | pace <folder> <ask> | name <folder> <ask> | peer <folder> <ask>";

/// A word of the reader.
#[derive(Debug, PartialEq, Eq)]
pub enum Call {
    /// `probe <folder>`: which service repo a folder is, and which story its branch is on.
    Probe(String),
    /// `jira <folder> <ask>`: the Jira card of the folder's story.
    Jira {
        folder: String,
        ask: String,
    },
    /// `jira-probe <folder> <ask>`: what Jira says changed, and a save when one is due.
    JiraProbe {
        folder: String,
        ask: String,
    },
    /// `board <folder> <ask>`: the whole board of the folder's story.
    Board {
        folder: String,
        ask: String,
    },
    /// `moves <folder> <ask>`: the Jira news of a card, from what was known (the folder is not read).
    Moves {
        ask: String,
    },
    Pace {
        ask: String,
    },
    Name {
        ask: String,
    },
    Peer {
        ask: String,
    },
}

impl Call {
    /// The words after the program's name; any other shape is a wrong call.
    pub fn parse(args: &[String]) -> Result<Call, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words[..] {
            ["probe", folder] => Ok(Call::Probe(folder.into())),
            ["jira", folder, ask] => Ok(Call::Jira {
                folder: folder.into(),
                ask: ask.into(),
            }),
            ["jira-probe", folder, ask] => Ok(Call::JiraProbe {
                folder: folder.into(),
                ask: ask.into(),
            }),
            ["board", folder, ask] => Ok(Call::Board {
                folder: folder.into(),
                ask: ask.into(),
            }),
            ["moves", _folder, ask] => Ok(Call::Moves { ask: ask.into() }),
            ["pace", _folder, ask] => Ok(Call::Pace { ask: ask.into() }),
            ["name", _folder, ask] => Ok(Call::Name { ask: ask.into() }),
            ["peer", _folder, ask] => Ok(Call::Peer { ask: ask.into() }),
            _ => Err(Error::WrongCall),
        }
    }
}

#[cfg(test)]
#[path = "tests/call.rs"]
mod tests;
