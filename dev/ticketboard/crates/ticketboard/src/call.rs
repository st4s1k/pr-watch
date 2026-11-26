use crate::Error;

pub const USAGE: &str = "ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask> | board <folder> <ask> | moves <folder> <ask> | pace <folder> <ask> | name <folder> <ask> | peer <folder> <ask>";

#[derive(Debug, PartialEq, Eq)]
pub enum Call {
    Probe(String),
    Jira { folder: String, ask: String },
    JiraProbe { folder: String, ask: String },
    Board { folder: String, ask: String },
    Moves { ask: String },
    Pace { ask: String },
    Name { ask: String },
    Peer { ask: String },
}

impl Call {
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
