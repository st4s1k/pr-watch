use serde_json::Value;

use crate::jira::{adf, Fail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageAddress {
    pub site: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfluencePage {
    pub id: String,
    pub title: String,
    pub version: u64,
    pub updated: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("not a Confluence page address (expected a /wiki/... link)")]
    NotWikiLink,
    #[error("not a Confluence page address (no page id found)")]
    NoPageId,
}

pub fn is_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.starts_with("https://") || trimmed.starts_with("http://")
}

pub fn parse_address(raw: &str) -> Result<PageAddress, AddressError> {
    let trimmed = raw.trim();
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or(AddressError::NotWikiLink)?;
    let scheme_len = trimmed.len() - after_scheme.len();
    let slash = after_scheme.find('/').ok_or(AddressError::NotWikiLink)?;
    let site = trimmed[..scheme_len + slash].to_string();
    let rest = &after_scheme[slash..];
    if !rest.starts_with("/wiki/") {
        return Err(AddressError::NotWikiLink);
    }
    let without_fragment = rest.split('#').next().unwrap_or(rest);
    let (path, query) = without_fragment
        .split_once('?')
        .map_or((without_fragment, ""), |(p, q)| (p, q));
    let id = page_id_from_path(path)
        .or_else(|| page_id_from_query(query))
        .ok_or(AddressError::NoPageId)?;
    Ok(PageAddress { site, id })
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_digit())
}

fn page_id_from_path(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    for (at, part) in parts.iter().enumerate() {
        if *part != "pages" {
            continue;
        }
        let next = parts.get(at + 1).copied()?;
        if is_digits(next) {
            return Some(next.to_string());
        }
        if next == "edit-v2" || next == "edit" {
            if let Some(after) = parts.get(at + 2).copied().filter(|s| is_digits(s)) {
                return Some(after.to_string());
            }
        }
    }
    None
}

fn page_id_from_query(query: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "pageId")
        .map(|(_, value)| value)
        .filter(|value| is_digits(value))
        .map(String::from)
}

pub fn fallback_name(raw: &str) -> String {
    let Ok(addr) = parse_address(raw) else {
        return raw.trim().to_string();
    };
    let without_fragment = raw.trim().split('#').next().unwrap_or(raw);
    let path = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(at) = parts.iter().position(|part| *part == addr.id) {
        if let Some(slug) = parts.get(at + 1).filter(|s| !s.is_empty()) {
            let clean = slug.replace(['+', '-'], " ").replace("%20", " ");
            let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
            if !words.is_empty() {
                return words;
            }
        }
    }
    format!("page-{}", addr.id)
}

pub fn is_safe_page_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn parse_page_json(body: &Value) -> Result<ConfluencePage, Fail> {
    let id = body["id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| body["id"].as_u64().map(|n| n.to_string()))
        .ok_or_else(|| Fail::Failed {
            status: None,
            line: "Confluence page answer is missing its id".into(),
        })?;
    if !is_safe_page_id(&id) {
        return Err(Fail::Failed {
            status: None,
            line: format!("Confluence page answer has an invalid id: {id}"),
        });
    }
    let title = body["title"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Fail::Failed {
            status: None,
            line: "Confluence page answer is missing its title".into(),
        })?
        .to_string();
    let version = body["version"]["number"]
        .as_u64()
        .ok_or_else(|| Fail::Failed {
            status: None,
            line: "Confluence page answer is missing its version".into(),
        })?;
    let raw_date = body["version"]["createdAt"]
        .as_str()
        .or_else(|| body["version"]["when"].as_str())
        .unwrap_or("");
    let updated: String = raw_date.chars().take(10).collect();
    let adf_value = &body["body"]["atlas_doc_format"]["value"];
    let doc = match adf_value {
        Value::String(raw) if !raw.trim().is_empty() => serde_json::from_str::<Value>(raw)
            .map_err(|_| Fail::Failed {
                status: None,
                line: "Confluence page body is not valid ADF JSON".into(),
            })?,
        Value::Object(_) => adf_value.clone(),
        _ => Value::Null,
    };
    let text = adf::plain(&doc);
    Ok(ConfluencePage {
        id,
        title,
        version,
        updated,
        text,
    })
}

#[cfg(test)]
#[path = "../tests/confluence.rs"]
mod tests;
