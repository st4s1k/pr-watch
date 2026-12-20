use super::{not_how, Parsed, Word};

#[derive(Debug, PartialEq, Eq)]
pub enum JiraWord<'a> {
    Login,
    Credential,
    Fetch {
        key: &'a str,
        file: Option<&'a str>,
    },
    Root(&'a [&'a str]),
    Sync {
        key: &'a str,
        service: Option<&'a str>,
    },
    Text(&'a [&'a str]),
    Search(&'a str),
    Comment {
        key: &'a str,
        file: &'a str,
    },
    Qa {
        key: &'a str,
        file: &'a str,
    },
    Row {
        key: &'a str,
        pr: &'a str,
        file: Option<&'a str>,
    },
    Line {
        key: &'a str,
        section: &'a str,
        old: &'a str,
        file: Option<&'a str>,
    },
    Create(&'a str),
    DescriptionGet {
        key: &'a str,
        file: &'a str,
    },
    DescriptionPut {
        key: &'a str,
        file: &'a str,
    },
    Transition {
        key: &'a str,
        id: Option<&'a str>,
    },
    Worklog {
        key: &'a str,
        time: &'a str,
    },
    Changes(&'a [&'a str]),
    Attachments {
        key: &'a str,
        dir: &'a str,
    },
    Render(&'a str),
    Parent {
        key: &'a str,
        parent: &'a str,
    },
    Assign {
        key: &'a str,
        who: &'a str,
    },
    Sprint {
        key: &'a str,
        sprint: &'a str,
    },
}

const WORDS: &str = "{bin} jira login | credential | fetch <KEY> [file] | root <KEY>... | sync <KEY> [service] | text <KEY>... [--facts] (--facts only prints the lines PR Watch would change in the status comment, all = every story of yours) | search <text> (finds up to 10 tickets whose text holds the words) | comment <KEY> <file> [--update <id>] [--reply-to <id>] [--dry-run] | qa <KEY> <file> [--dry-run] (replaces the story's whole For QA part) | row <KEY> <PR> <file>|--remove [--dry-run] (changes or removes only that PR's row of the Pull requests table) | line <KEY> <section> <old-line-match> <file>|--remove [--dry-run] (changes or removes only the one line under that heading that holds the words) | create <body.md> --project <P> --type <T> --like <KEY> [--parent <KEY>] [--relates <K1,K2>] [--labels <A,B>] [--dry-run] | description <KEY> get|put <file> [--dry-run] | transition <KEY> [<id>] [--words <file>|none] (--words puts the changed sections of the story's status comment up with the move) | worklog <KEY> <time> [--comment <text>] [--started <time>] [--dry-run] | changes [--mark] <KEY>... | attachments <KEY> <dir> | render <file.xml> [--comments] [--no-desc] | parent <KEY> <PARENT> | assign <KEY> <name|me|account id> | sprint <KEY> <active|name|id>";

pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<JiraWord<'a>> {
    Ok(match rest {
        ["login"] => JiraWord::Login,
        ["credential"] => JiraWord::Credential,
        ["fetch", key] => JiraWord::Fetch { key, file: None },
        ["fetch", key, file] => JiraWord::Fetch {
            key,
            file: Some(file),
        },
        ["root", keys @ ..] if !keys.is_empty() => JiraWord::Root(keys),
        ["sync", key] => JiraWord::Sync { key, service: None },
        ["sync", key, service] => JiraWord::Sync {
            key,
            service: Some(service),
        },
        ["text", keys @ ..] if !keys.is_empty() => JiraWord::Text(keys),
        ["search", text] => JiraWord::Search(text),
        ["comment", key, file] => JiraWord::Comment { key, file },
        ["qa", key, file] => JiraWord::Qa { key, file },
        ["row", key, pr] => JiraWord::Row {
            key,
            pr,
            file: None,
        },
        ["row", key, pr, file] => JiraWord::Row {
            key,
            pr,
            file: Some(file),
        },
        ["line", key, section, old] => JiraWord::Line {
            key,
            section,
            old,
            file: None,
        },
        ["line", key, section, old, file] => JiraWord::Line {
            key,
            section,
            old,
            file: Some(file),
        },
        ["create", body] => JiraWord::Create(body),
        ["description", key, "get", file] => JiraWord::DescriptionGet { key, file },
        ["description", key, "put", file] => JiraWord::DescriptionPut { key, file },
        ["transition", key] => JiraWord::Transition { key, id: None },
        ["transition", key, id] => JiraWord::Transition { key, id: Some(id) },
        ["worklog", key, time] => JiraWord::Worklog { key, time },
        ["changes", keys @ ..] if !keys.is_empty() => JiraWord::Changes(keys),
        ["attachments", key, dir] => JiraWord::Attachments { key, dir },
        ["render", file] => JiraWord::Render(file),
        ["parent", key, parent] => JiraWord::Parent { key, parent },
        ["assign", key, who] => JiraWord::Assign { key, who },
        ["sprint", key, sprint] => JiraWord::Sprint { key, sprint },
        _ => return Err(not_how(Word::Jira, WORDS)),
    })
}

#[cfg(test)]
#[path = "tests/jira.rs"]
mod tests;
