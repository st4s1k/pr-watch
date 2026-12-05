use super::donegit::git;
use super::sessions::work_of;
use crate::cmds::devhome::DevHome;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const LINES: usize = 4000;
const SHOWN: usize = 6;
const PLACES: usize = 6;
const NOT_THE_ERROR: [&str; 3] = ["Traceback", "During handling", "The above exception"];

static HEAD: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(FAIL|ERROR): (\S+) \(([\p{L}\p{N}_.]+)\)"));
static SEP: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^(-{20,}|={20,})$"));
static SECTION: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^== (.+)$"));
static PLACE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^([\p{L}\p{N}_./-]+:\d+):"));
static RAN: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^Ran [1-9]\d* tests?"));

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Failure {
    pub name: String,
    pub lines: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SuiteLog {
    pub tag: String,
    pub failed: Vec<Failure>,
    pub log: Vec<String>,
    pub cut: usize,
}

pub(crate) fn is_error(line: &str) -> bool {
    !line.trim().is_empty()
        && !line.starts_with(char::is_whitespace)
        && !NOT_THE_ERROR.iter().any(|n| line.starts_with(n))
}

pub(crate) fn failures(lines: &[&str], root: &str) -> Vec<Failure> {
    let (mut found, mut seen, mut i) = (vec![], HashSet::new(), 0);
    while i < lines.len() {
        let Some(m) = HEAD.captures(lines[i]) else {
            i += 1;
            continue;
        };
        let name = format!("{}.{}", m[3].replacen("tests.", "", 1), &m[2]);
        let mut j = i + 1;
        while j < lines.len() && !lines[j].starts_with("Traceback") && !HEAD.is_match(lines[j]) {
            j += 1;
        }
        let mut k = j + 1;
        let mut block = vec![];
        while k < lines.len() && !SEP.is_match(lines[k]) && !HEAD.is_match(lines[k]) {
            block.push(lines[k]);
            k += 1;
        }
        let shown = match block.iter().position(|l| is_error(l)) {
            Some(at) => &block[at.saturating_sub(2)..],
            None => &block[block.len().saturating_sub(3)..],
        };
        if seen.insert(name.clone()) {
            let said = shown
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.trim_end().replace(root, ""))
                .take(SHOWN)
                .collect();
            found.push(Failure { name, lines: said });
        }
        i = k;
    }
    found
}

fn checks(lines: &[&str]) -> Vec<Failure> {
    let mut places: Vec<Vec<String>> = vec![];
    let mut found: Vec<(String, String, usize)> = vec![];
    let mut section: Option<(String, usize)> = None;
    for line in lines {
        if let Some(h) = SECTION.captures(line) {
            places.push(vec![]);
            section = Some((h[1].trim().to_string(), places.len() - 1));
            continue;
        }
        let Some((name, at)) = &section else { continue };
        if let Some(p) = PLACE.captures(line).filter(|_| places[*at].len() < PLACES) {
            places[*at].push(p[1].to_string());
        }
        let failed = line
            .strip_prefix("FAIL ")
            .filter(|w| !w.is_empty() && !w.starts_with(':'));
        if let (Some(words), true) = (failed, name != "tests") {
            let slug: String = name
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let slug = slug
                .split('-')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            found.push((format!("check.{slug}"), words.to_string(), *at));
        }
    }
    found
        .into_iter()
        .map(|(name, words, at)| Failure {
            name,
            lines: std::iter::once(words).chain(places[at].clone()).collect(),
        })
        .collect()
}

fn root_of(tools: &Path) -> String {
    format!("{}/", work_of(tools).join("test").display())
}

pub fn read(tools: &Path, tag: &str) -> Result<SuiteLog, Error> {
    let sha = match tag.strip_prefix("main ") {
        Some(short) => short.to_string(),
        None => git(
            &tools.join(".."),
            &["rev-list", "-n1", tag],
            &format!("git rev-list of {tag}"),
        )?
        .trim()
        .to_string(),
    };
    let sha = sha.as_str();
    if sha.is_empty() {
        return Err(Error::Unread(format!("No suite log for {tag}.")));
    }
    let path = DevHome::of(tools)
        .join("sessions")
        .join(format!("suite-{}.log", &sha[..sha.len().min(7)]));
    let shown = format!(
        "sessions/{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("")
    );
    let text = |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
    let full = match text(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(Error::Unread(format!(
                "No suite log for {tag}: {shown} is gone."
            )))
        }
        Err(e) => {
            return Err(Error::IoAt {
                at: shown,
                source: e,
            })
        }
    };
    let rerun = text(&PathBuf::from(format!("{}.rerun", path.display()))).ok();
    let (full, rerun): (Vec<&str>, Option<Vec<&str>>) = (
        full.lines().collect(),
        rerun.as_deref().map(|t| t.lines().collect()),
    );
    let ran = rerun.as_ref().is_some_and(|r| {
        r.iter().any(|l| RAN.is_match(l)) && !r.iter().any(|l| l.starts_with("ALL CHECKS PASSED"))
    });
    let mut whole: Vec<String> = full.iter().map(std::string::ToString::to_string).collect();
    if let Some(r) = rerun.as_ref().filter(|r| !r.is_empty()) {
        whole.extend([
            String::new(),
            format!("── the rerun of the failed tests {}", "─".repeat(40)),
        ]);
        whole.extend(r.iter().map(std::string::ToString::to_string));
    }
    let from = if ran {
        rerun.as_deref().unwrap_or(&[])
    } else {
        &full[..]
    };
    let root = root_of(tools);
    let failed = failures(from, &root)
        .into_iter()
        .chain(checks(from))
        .collect();
    let cut = whole.len().saturating_sub(LINES);
    Ok(SuiteLog {
        tag: tag.into(),
        failed,
        log: whole.split_off(cut),
        cut,
    })
}
