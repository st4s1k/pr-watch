use serde_json::{json, Value};

use crate::facts::{str_of, text};
use crate::jira::asked;
use crate::words::Words;
use crate::Error;

const OPEN: &str = "<cross-session-message";
const CLOSE: &str = "</cross-session-message>";
const NOTICE: &str = "[cross-session delivery notice]";

#[derive(Debug, Default, PartialEq)]
pub struct Said {
    pub key: String,
    pub name: String,
    pub notice: Option<String>,
    pub text: String,
}

impl Said {
    pub fn to_json(&self) -> Value {
        json!({"key": self.key, "name": self.name, "notice": self.notice, "text": self.text})
    }
}

fn whose(sessions: &[Value], address: &str, name: &str) -> String {
    let found = sessions.iter().find(|session| {
        let socket = str_of(session, "socket");
        let called = str_of(session, "name");
        str_of(session, "sessionId") == address
            || (!socket.is_empty() && format!("uds:{socket}") == address)
            || (!address.is_empty() && called == address)
            || (!name.is_empty() && called == name)
    });
    match found {
        Some(session) => text(session, "sessionId"),
        None if address.is_empty() => name.to_string(),
        None => address.to_string(),
    }
}

fn attribute(tag: &str, key: &str) -> String {
    let needle = format!("{key}=\"");
    tag.match_indices(&needle)
        .filter(|(at, _)| !tag[..*at].chars().next_back().is_some_and(Words::is_word))
        .find_map(|(at, _)| {
            let rest = &tag[at + needle.len()..];
            rest.find('"').map(|end| rest[..end].to_string())
        })
        .unwrap_or_default()
}

fn envelope(text: &str) -> Option<(String, String, String)> {
    text.match_indices(OPEN).find_map(|(at, _)| {
        let rest = &text[at + OPEN.len()..];
        let word_goes_on = rest.chars().next().is_some_and(Words::is_word);
        let shut = rest.find('>').filter(|_| !word_goes_on)?;
        let body = &rest[shut + 1..];
        let end = body.find(CLOSE)?;
        let tag = &rest[..shut];
        Some((
            attribute(tag, "from"),
            attribute(tag, "from-name"),
            body[..end].trim().to_string(),
        ))
    })
}

fn is_notice(text: &str) -> bool {
    text.to_ascii_lowercase().contains(NOTICE)
}

fn first_sentence(text: &str) -> &str {
    let mut before = ' ';
    for (at, c) in text.char_indices() {
        if c == '\n' || (before == '.' && c.is_whitespace()) {
            return &text[..at];
        }
        before = c;
    }
    text
}

fn notice_line(text: &str) -> String {
    let trimmed = text.trim_start();
    let body = match trimmed.get(..NOTICE.len()) {
        Some(head) if head.eq_ignore_ascii_case(NOTICE) => trimmed[NOTICE.len()..].trim_start(),
        _ => text,
    };
    first_sentence(body).trim().to_string()
}

fn notice_key(sessions: &[Value], talks: &[Value], notice: &str) -> String {
    let named = sessions
        .iter()
        .rev()
        .filter(|session| {
            let name = str_of(session, "name");
            !name.is_empty() && notice.contains(name)
        })
        .max_by_key(|session| str_of(session, "name").len());
    if let Some(session) = named {
        return text(session, "sessionId");
    }
    talks
        .iter()
        .rev()
        .find(|talk| str_of(talk, "last") == "out")
        .map_or_else(String::new, |talk| text(talk, "key"))
}

pub fn received(sessions: &[Value], talks: &[Value], kind: &str, text: &str) -> Said {
    if is_notice(text) {
        return Said {
            key: notice_key(sessions, talks, text),
            notice: Some(notice_line(text)),
            ..Said::default()
        };
    }
    if kind != "peer" && kind != "peer-send-message" {
        return Said::default();
    }
    match envelope(text) {
        Some((from, name, body)) => Said {
            key: whose(sessions, &from, &name),
            name,
            notice: None,
            text: body,
        },
        None => Said::default(),
    }
}

pub fn sent(sessions: &[Value], to: &str) -> Said {
    let key = whose(sessions, to, "");
    let name = sessions
        .iter()
        .find(|session| str_of(session, "sessionId") == key)
        .map_or_else(|| to.to_string(), |session| text(session, "name"));
    Said {
        key,
        name,
        ..Said::default()
    }
}

fn items(list: &Value) -> &[Value] {
    list.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub(crate) fn word(ask: &str) -> Result<String, Error> {
    let ask = asked(ask)?;
    let sessions = items(&ask["sessions"]);
    let said = if let Some(to) = ask["sent"].as_str() {
        sent(sessions, to)
    } else if ask["received"].is_object() {
        let got = &ask["received"];
        received(
            sessions,
            items(&ask["talks"]),
            str_of(got, "kind"),
            str_of(got, "text"),
        )
    } else {
        Said::default()
    };
    Ok(format!("{}\n", said.to_json()))
}

#[cfg(test)]
#[path = "tests/peers.rs"]
mod tests;
