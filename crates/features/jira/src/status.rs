//! The story's comments, and the one status comment among them (the pr-implement skill's "The status comment": a
//! `#### Status` heading first, edited in place by every session of the story).
use prw_core::jira::adf::plain;
use prw_core::jira::{Fail, Jira};
use serde_json::Value;

/// Every comment on `key`, newest first, a page at a time.
pub fn comments(jira: &Jira, key: &str) -> Result<Vec<Value>, Fail> {
    let (mut start, mut found) = (0usize, Vec::new());
    loop {
        let got = jira.get(&format!(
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

/// The story's newest status comment, as Jira sent it.
pub fn status_comment(jira: &Jira, story: &str) -> Result<Option<Value>, Fail> {
    Ok(comments(jira, story)?
        .into_iter()
        .find(|comment| status_text(comment).is_some()))
}
