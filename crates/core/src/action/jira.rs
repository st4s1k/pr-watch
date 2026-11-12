//! The words of `prw jira <word> ...`, typed. Each is parsed once, by `Action::parse`. A call in a shape no word
//! of Jira takes parses into the line that says how they are written (`Parsed`).
use super::{not_how, Parsed, Word};

/// A word of `prw jira`.
#[derive(Debug, PartialEq, Eq)]
pub enum JiraWord<'a> {
    Login,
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
    Comment {
        key: &'a str,
        file: &'a str,
    },
    Qa {
        key: &'a str,
        file: &'a str,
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
}

const WORDS: &str = "prw jira login | fetch <KEY> [file] | root <KEY>... | sync <KEY> [service] | text <KEY>... | comment <KEY> <file> [--update <id>] [--reply-to <id>] [--dry-run] | qa <KEY> <file> [--dry-run] | create <body.md> --project <P> --type <T> --like <KEY> [--parent <KEY>] [--relates <K1,K2>] [--labels <A,B>] [--dry-run] | description <KEY> get|put <file> [--dry-run] | transition <KEY> [<id>] | worklog <KEY> <time> [--comment <text>] [--started <time>] [--dry-run] | changes [--mark] <KEY>... | attachments <KEY> <dir> | render <file.xml> [--comments] [--no-desc]";

/// The words after `jira`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<JiraWord<'a>> {
    Ok(match rest {
        ["login"] => JiraWord::Login,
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
        ["comment", key, file] => JiraWord::Comment { key, file },
        ["qa", key, file] => JiraWord::Qa { key, file },
        ["create", body] => JiraWord::Create(body),
        ["description", key, "get", file] => JiraWord::DescriptionGet { key, file },
        ["description", key, "put", file] => JiraWord::DescriptionPut { key, file },
        ["transition", key] => JiraWord::Transition { key, id: None },
        ["transition", key, id] => JiraWord::Transition { key, id: Some(id) },
        ["worklog", key, time] => JiraWord::Worklog { key, time },
        ["changes", keys @ ..] if !keys.is_empty() => JiraWord::Changes(keys),
        ["attachments", key, dir] => JiraWord::Attachments { key, dir },
        ["render", file] => JiraWord::Render(file),
        _ => return Err(not_how(Word::Jira, WORDS)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::usage;

    #[test]
    fn a_word_of_jira_parses_into_its_ticket_and_its_own_fields() {
        assert_eq!(parse(&["login"]), Ok(JiraWord::Login));
        assert_eq!(
            parse(&["fetch", "SHOP-12"]),
            Ok(JiraWord::Fetch {
                key: "SHOP-12",
                file: None
            })
        );
        assert_eq!(
            parse(&["transition", "SHOP-12", "31"]),
            Ok(JiraWord::Transition {
                key: "SHOP-12",
                id: Some("31")
            })
        );
        assert_eq!(
            parse(&["description", "SHOP-12", "put", "body.md"]),
            Ok(JiraWord::DescriptionPut {
                key: "SHOP-12",
                file: "body.md"
            })
        );
        assert_eq!(
            parse(&["changes", "SHOP-12", "SHOP-13"]),
            Ok(JiraWord::Changes(&["SHOP-12", "SHOP-13"]))
        );
    }

    #[test]
    fn any_other_shape_parses_into_the_line_that_says_how_jira_is_written() {
        for rest in [
            &[][..],
            &["root"],
            &["fetch", "SHOP-12", "a", "b"],
            &["description", "SHOP-12", "drop", "body.md"],
            &["board"],
        ] {
            assert_eq!(
                parse(rest),
                Err(usage(format!(
                    "that is not how prw jira is written: {WORDS}"
                ))),
                "{rest:?}"
            );
        }
    }
}
