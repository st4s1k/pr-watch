use chrono::{DateTime, FixedOffset};
use prw_core::jira::adf::plain;
use prw_core::jira::ticket::Comment;
use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use prw_core::ticketboard::TicketBoard;
use serde_json::{json, Value};

pub struct Issue<'a> {
    jira: &'a dyn JiraRest,
    key: &'a str,
}

impl<'a> Issue<'a> {
    pub fn of(jira: &'a dyn JiraRest, key: &'a str) -> Self {
        Self { jira, key }
    }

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

    pub fn status_comment(&self) -> Result<Option<Value>, Fail> {
        Ok(self
            .comments()?
            .into_iter()
            .find(|comment| status_text(comment).is_some()))
    }

    pub fn status_text_of(comment: &Comment) -> Option<String> {
        let text = comment.text().replace('*', "");
        text.trim_start_matches('#')
            .trim_start()
            .to_lowercase()
            .starts_with("status")
            .then_some(text)
    }

    pub fn status_comment_on(board: &dyn TicketBoard, key: &str) -> Result<Option<Comment>, Fail> {
        Ok(board
            .comments(key)?
            .into_iter()
            .find(|comment| Self::status_text_of(comment).is_some()))
    }

    pub fn transition(&self, id: &str) -> Result<(), Fail> {
        let path = format!("/rest/api/3/issue/{}/transitions", self.key);
        match self.jira.post(&path, &json!({"transition": {"id": id}})) {
            Ok(_) => Ok(()),
            Err(fail) => Err(self.with_needs(&path, id, fail)),
        }
    }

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

pub fn parent_of(comment: &Value) -> Option<String> {
    match &comment["parentId"] {
        Value::String(id) if !id.is_empty() => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

pub fn status_text(comment: &Value) -> Option<String> {
    let text = plain(&comment["body"]).replace('*', "");
    text.trim_start_matches('#')
        .trim_start()
        .to_lowercase()
        .starts_with("status")
        .then_some(text)
}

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

pub fn time(text: &str) -> Option<i64> {
    moment(text).map(|when| when.timestamp())
}

#[cfg(test)]
#[path = "tests/issue.rs"]
mod tests;
