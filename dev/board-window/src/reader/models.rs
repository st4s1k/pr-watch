use super::Kept;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub(crate) const ALIASES: [&str; 4] = ["opus", "fable", "sonnet", "haiku"];
const LOOKED: usize = 400;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ModelRow {
    pub alias: String,
    pub version: String,
    pub line: String,
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |c| {
        c.to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

fn unbracket(text: &str) -> (&str, Option<&str>) {
    let Some(inner) = text.strip_suffix(']').and_then(|t| t.rsplit_once('[')) else {
        return (text, None);
    };
    let (rest, word) = inner;
    if !word.is_empty() && word.chars().all(|c| c.is_alphanumeric() || c == '_') {
        (rest, Some(word))
    } else {
        (text, None)
    }
}

fn id_in_words(id: &str) -> Option<String> {
    let start = id.match_indices("claude-").map(|(i, _)| i).find(|&i| {
        i == 0 || {
            let prefix = &id[..i];
            prefix.len() >= 2
                && prefix.ends_with('.')
                && prefix
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_.-".contains(c))
        }
    })?;
    let mut parts = id[start + "claude-".len()..].split('-');
    let word = parts
        .next()
        .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase()))?;
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let major = parts.next().filter(|p| digits(p))?;
    let mut rest = parts.peekable();
    let minor = rest.next_if(|p| digits(p) && p.len() <= 2);
    rest.next_if(|p| digits(p) && p.len() == 8);
    let is_version = |p: &str| {
        p.strip_prefix('v').is_some_and(|v| {
            let (a, b) = v.split_once(':').map_or((v, None), |(a, b)| (a, Some(b)));
            digits(a) && b.is_none_or(digits)
        })
    };
    rest.next_if(|p| is_version(p));
    if rest.next().is_some() {
        return None;
    }
    Some(format!(
        "{} {major}{}",
        capital(word),
        minor.map_or(String::new(), |m| format!(".{m}"))
    ))
}

fn gemini_in_words(id: &str) -> Option<String> {
    let parts: Vec<&str> = id.strip_prefix("gemini-")?.split('-').collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
    {
        return None;
    }
    let words = parts.iter().map(|p| {
        if p.starts_with(|c: char| c.is_ascii_digit()) {
            (*p).to_string()
        } else {
            capital(p)
        }
    });
    Some(
        std::iter::once("Gemini".to_string())
            .chain(words)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

pub fn name(model: &str) -> String {
    let text = model.trim();
    let (rest, bracket) = unbracket(text);
    let big = bracket
        .and_then(|b| b.strip_suffix(['m', 'M']))
        .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
    let words = match id_in_words(rest).or_else(|| gemini_in_words(rest)) {
        Some(w) => w,
        None if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphabetic()) => capital(rest),
        None => rest.to_string(),
    };
    match big {
        Some(n) if !words.is_empty() => format!("{words} {n}M"),
        _ => words,
    }
}

pub(crate) fn ran(text: &str) -> (String, String) {
    let mut parts = text
        .lines()
        .next()
        .unwrap_or("")
        .split(" · ")
        .map(str::trim);
    let first = parts.next().unwrap_or("");
    let first = if matches!(
        first,
        "plan"
            | "build"
            | "review"
            | "retry"
            | "groom"
            | "dig"
            | "docsweep"
            | "docsfull"
            | "doctor"
            | "triage"
            | "finder"
            | "optimizer"
    ) {
        parts.next().unwrap_or("")
    } else {
        first
    };
    (first.to_string(), parts.next().unwrap_or("").to_string())
}

pub(crate) fn without_big(words: &str) -> &str {
    match words.rsplit_once(' ') {
        Some((rest, n))
            if n.strip_suffix('M')
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) =>
        {
            rest
        }
        _ => words,
    }
}

fn from_sessions(kept: &mut Kept, sessions: &Path) -> Vec<Option<String>> {
    let listed = kept.listed.names(sessions);
    let mut names: Vec<String> = listed
        .iter()
        .filter(|n| Path::new(n).extension().is_some_and(|e| e == "how") && !n.starts_with('.'))
        .cloned()
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    let mut found: Vec<Option<String>> = vec![None; ALIASES.len()];
    for file in names.into_iter().take(LOOKED) {
        let Some(text) = kept.read(&sessions.join(&file)) else {
            continue;
        };
        let ran = ran(&text).0;
        let Some(at) = ALIASES
            .iter()
            .position(|a| *a == ran)
            .filter(|&i| found[i].is_none())
        else {
            continue;
        };
        let model = kept
            .read(&sessions.join(format!("{}.model", &file[..file.len() - 4])))
            .unwrap_or_default();
        let seen = name(&model);
        let seen = without_big(&seen);
        if !seen.is_empty() {
            found[at] = Some(seen.to_string());
        }
        if found.iter().all(Option::is_some) {
            break;
        }
    }
    found
}

fn from_cache(kept: &mut Kept, home: &Path) -> Vec<Option<(String, String)>> {
    let json = kept.json(&home.join(".claude.json")).unwrap_or_default();
    let rows = json["additionalModelOptionsCache"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut found: Vec<Option<(String, String)>> = vec![None; ALIASES.len()];
    for row in rows {
        let alias = row["label"].as_str().unwrap_or("").trim().to_lowercase();
        let description = row["description"].as_str().unwrap_or("");
        let mut parts = description.split(" · ");
        let version = parts.next().unwrap_or("").trim();
        let line = parts.collect::<Vec<_>>().join(" · ");
        if let (Some(at), false) = (ALIASES.iter().position(|a| *a == alias), version.is_empty()) {
            found[at] = Some((version.to_string(), line.trim().to_string()));
        }
    }
    found
}

fn from_pins(kept: &mut Kept, home: &Path) -> Vec<Option<String>> {
    let json = [".claude/settings.json", "settings.json"]
        .iter()
        .find_map(|file| kept.json(&home.join(file)))
        .unwrap_or_default();
    ALIASES
        .iter()
        .map(|alias| {
            let pin = format!("ANTHROPIC_DEFAULT_{}_MODEL", alias.to_uppercase());
            let pinned = name(json["env"][&pin].as_str()?);
            let version = without_big(&pinned);
            (!version.is_empty()).then(|| version.to_string())
        })
        .collect()
}

pub fn versions(kept: &mut Kept, sessions: &Path, home: &Path) -> Vec<ModelRow> {
    let pinned = from_pins(kept, home);
    let cached = from_cache(kept, home);
    let seen = from_sessions(kept, sessions);
    ALIASES
        .iter()
        .enumerate()
        .map(|(i, alias)| {
            let (version, line) = match (pinned[i].as_ref().or(seen[i].as_ref()), &cached[i]) {
                (Some(v), Some((cv, line))) if cv == v => (v.clone(), line.clone()),
                (Some(v), _) => (v.clone(), String::new()),
                (None, Some((v, line))) => (v.clone(), line.clone()),
                (None, None) => (name(alias), String::new()),
            };
            ModelRow {
                alias: (*alias).to_string(),
                version,
                line,
            }
        })
        .collect()
}
