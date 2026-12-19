use super::sonarscan::{json_from, sonar_text};
use crate::Error;
use lazy_regex::regex;
use std::path::Path;

const PAGE: u64 = 500;
const MOST_PAGES: u64 = 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issue {
    pub key: String,
    pub quality: String,
    pub rule: String,
    pub file: String,
    pub line: u64,
    pub message: String,
    pub hash: String,
}

pub fn scan_error(text: &str) -> String {
    let error = regex!(r"(^|\s|\[)ERROR(\s|\])");
    let stack = regex!(r"^at\s");
    let note = regex!(r"^(\S+\s+)?\[?(WARN|INFO)\b");
    let all: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let plain = || all.iter().find(|l| !stack.is_match(l) && !note.is_match(l));
    all.iter()
        .find(|l| error.is_match(l))
        .or_else(plain)
        .or(all.first())
        .map_or(String::new(), std::string::ToString::to_string)
}

pub fn issues_of(pages: &[String]) -> Vec<Issue> {
    let text = |i: &serde_json::Value, key: &str| i[key].as_str().unwrap_or("").to_string();
    let issue = |i: &serde_json::Value| {
        let component = text(i, "component");
        let file = component
            .split_once(':')
            .map_or(component.as_str(), |(_, file)| file)
            .to_string();
        let impacts = i["impacts"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(|impact| impact["softwareQuality"].as_str());
        let quality = impacts
            .into_iter()
            .find(|q| matches!(*q, "RELIABILITY" | "SECURITY"))
            .unwrap_or("")
            .to_string();
        Issue {
            key: text(i, "key"),
            quality,
            rule: text(i, "rule"),
            file,
            line: i["line"].as_u64().unwrap_or(0),
            message: text(i, "message"),
            hash: text(i, "hash"),
        }
    };
    let page = |page: &String| {
        json_from(page).and_then(|json| {
            Some(
                json["issues"]
                    .as_array()?
                    .iter()
                    .map(issue)
                    .collect::<Vec<_>>(),
            )
        })
    };
    pages.iter().filter_map(page).flatten().collect()
}

pub(crate) fn all_issues(sonar: &Path, project: &str, more: &str) -> Result<Vec<Issue>, Error> {
    let mut pages = vec![];
    for p in 1..=MOST_PAGES {
        let path = format!("/api/issues/search?componentKeys={project}{more}&issueStatuses=OPEN,CONFIRMED&ps={PAGE}&p={p}");
        let text = sonar_text(sonar, "get", &path, None)?;
        let total = json_from(&text)
            .and_then(|json| json["total"].as_u64())
            .ok_or_else(|| Error::Failed("sonar api: no total in its answer".into()))?;
        pages.push(text);
        if p * PAGE >= total {
            break;
        }
    }
    Ok(issues_of(&pages))
}

#[cfg(test)]
#[path = "tests/sonarissues.rs"]
mod tests;
