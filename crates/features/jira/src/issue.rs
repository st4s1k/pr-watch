//! An issue's comments, and the one status comment among them (the pr-implement skill's "The status comment": a
//! `#### Status` heading first, edited in place by every session of the story), and its moves to another status.
use chrono::{DateTime, FixedOffset};
use prw_core::jira::adf::plain;
use prw_core::jira::{Fail, Jira};
use serde_json::{json, Value};

/// One issue of Jira: its comments and its moves.
pub struct Issue<'a> {
    jira: &'a Jira,
    key: &'a str,
}

impl<'a> Issue<'a> {
    pub fn of(jira: &'a Jira, key: &'a str) -> Self {
        Self { jira, key }
    }

    /// Every comment on `key`, newest first, a page at a time.
    pub fn comments(&self) -> Result<Vec<Value>, Fail> {
        let key = self.key;
        let (mut start, mut found) = (0usize, Vec::new());
        loop {
            let got = self.jira.get(&format!(
                "/rest/api/3/issue/{key}/comment?startAt={start}&maxResults=100&orderBy=-created"
            ))?;
            let page = got["comments"].as_array().cloned().unwrap_or_default();
            start += page.len();
            found.extend(page.iter().cloned());
            let more = got["total"]
                .as_u64()
                .map_or(page.len() >= 100, |total| (start as u64) < total);
            if page.is_empty() || !more {
                return Ok(found);
            }
        }
    }

    /// The newest status comment, as Jira sent it.
    pub fn status_comment(&self) -> Result<Option<Value>, Fail> {
        Ok(self
            .comments()?
            .into_iter()
            .find(|comment| status_text(comment).is_some()))
    }

    /// Applies the move `id`. A 400 is Jira asking for fields the move needs: the failure says which.
    pub fn transition(&self, id: &str) -> Result<(), Fail> {
        let path = format!("/rest/api/3/issue/{}/transitions", self.key);
        match self.jira.post(&path, &json!({"transition": {"id": id}})) {
            Ok(_) => Ok(()),
            Err(fail) => Err(self.with_needs(&path, id, fail)),
        }
    }

    /// `fail`, and for a 400 the names of the fields the move `id` requires (Jira's `expand=transitions.fields`).
    fn with_needs(&self, path: &str, id: &str, fail: Fail) -> Fail {
        let Fail::Failed {
            status: Some(400),
            line,
        } = &fail
        else {
            return fail;
        };
        let said = self.jira.get(&format!(
            "{path}?transitionId={id}&expand=transitions.fields"
        ));
        let names: Vec<&str> = said
            .iter()
            .flat_map(|said| said["transitions"].as_array().into_iter().flatten())
            .filter(|one| one["id"] == id)
            .filter_map(|one| one["fields"].as_object())
            .flat_map(|fields| fields.values())
            .filter(|field| field["required"] == true)
            .filter_map(|field| field["name"].as_str())
            .collect();
        if names.is_empty() {
            return fail;
        }
        Fail::Failed {
            status: Some(400),
            line: format!("{line}; the move needs: {}", names.join(", ")),
        }
    }
}

/// The id of the comment this one replies to (Jira's `parentId`, a string or a number); none for a first comment.
pub fn parent_of(comment: &Value) -> Option<String> {
    match &comment["parentId"] {
        Value::String(id) if !id.is_empty() => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

/// The comment's plain text when it is a status comment, with no markup stars.
pub fn status_text(comment: &Value) -> Option<String> {
    let text = plain(&comment["body"]).replace('*', "");
    text.trim_start_matches('#')
        .trim_start()
        .to_lowercase()
        .starts_with("status")
        .then_some(text)
}

/// Jira's own time ("2026-10-28T10:00:00.000+0200", the fraction dropped) or an RFC 2822 one.
pub(crate) fn moment(text: &str) -> Option<DateTime<FixedOffset>> {
    let text = text.trim();
    let plain = match (text.find('.'), text.rfind(['+', '-'])) {
        (Some(dot), Some(zone)) if zone > dot => format!("{}{}", &text[..dot], &text[zone..]),
        _ => text.to_string(),
    };
    DateTime::parse_from_str(&plain, "%Y-%m-%dT%H:%M:%S%z")
        .or_else(|_| DateTime::parse_from_rfc2822(text))
        .ok()
}

/// Jira's time as epoch seconds.
pub fn time(text: &str) -> Option<i64> {
    moment(text).map(|when| when.timestamp())
}
