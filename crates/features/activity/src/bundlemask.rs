use std::collections::BTreeMap;
use std::path::Path;

use prw_core::redact::Redact;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Host,
    SlugOrPath,
    Word,
}

struct Entry {
    needle: String,
    stand_in: String,
    kind: Kind,
}

struct ShortRepo {
    needle: String,
    stand_in: String,
}

pub struct BundleMask {
    entries: Vec<Entry>,
    short_repos: Vec<ShortRepo>,
    tickets: BTreeMap<String, String>,
}

impl BundleMask {
    const SKIP_PREFIXES: [&str; 14] = [
        "UTF", "SHA", "ISO", "HTTP", "HTTPS", "TLS", "AES", "RSA", "RFC", "MIME", "BASE", "ANSI",
        "ASCII", "TICKET",
    ];

    pub fn from_config(cfg: &Value, home: Option<&Path>) -> Self {
        let mut hosts: BTreeMap<String, String> = BTreeMap::new();
        let mut repos: BTreeMap<String, String> = BTreeMap::new();
        let mut logins: BTreeMap<String, String> = BTreeMap::new();
        let mut paths: BTreeMap<String, String> = BTreeMap::new();
        let mut short_map: BTreeMap<String, String> = BTreeMap::new();
        let mut entries: Vec<Entry> = Vec::new();

        if let Some(raw) = cfg["github_host"].as_str() {
            Self::push_host(raw, &mut hosts, &mut entries);
        }
        if let Some(raw) = cfg["jira_site"].as_str() {
            Self::push_host(raw, &mut hosts, &mut entries);
        }
        if let Some(list) = cfg["repos"].as_array() {
            for entry in list {
                if let Some(raw) = entry["host"].as_str() {
                    Self::push_host(raw, &mut hosts, &mut entries);
                }
                if let Some(raw) = entry["me"].as_str() {
                    Self::push_word("login", raw, &mut logins, &mut entries);
                }
                if let Some(raw) = entry["repo"].as_str() {
                    let stand_in = Self::push_repo(
                        raw,
                        entry["name"].as_str(),
                        &mut repos,
                        &mut short_map,
                        &mut entries,
                    );
                    let _ = stand_in;
                }
                if let Some(envs) = entry["environments"].as_array() {
                    for env in envs {
                        if let Some(raw) = env["repo"].as_str() {
                            Self::push_repo_ref(raw, &mut repos, &mut short_map, &mut entries);
                        }
                    }
                }
                if let Some(raw) = entry["folder"].as_str() {
                    Self::push_folder(raw, home, &mut paths, &mut entries);
                }
            }
        }
        if let Some(raw) = cfg["me"].as_str() {
            Self::push_word("login", raw, &mut logins, &mut entries);
        }
        if let Some(groups) = cfg["groups"].as_object() {
            for members in groups.values() {
                if let Some(list) = members.as_array() {
                    for member in list {
                        if let Some(raw) = member.as_str() {
                            Self::push_word("login", raw, &mut logins, &mut entries);
                        }
                    }
                }
            }
        }
        if let Some(rules) = cfg["rules"].as_array() {
            for rule in rules {
                if let Some(raw) = rule["author"].as_str() {
                    Self::push_word("login", raw, &mut logins, &mut entries);
                }
                if let Some(raw) = rule["repo"].as_str() {
                    Self::push_repo_ref(raw, &mut repos, &mut short_map, &mut entries);
                }
            }
        }
        if let Some(raw) = cfg["tickets_dir"].as_str() {
            Self::push_folder(raw, home, &mut paths, &mut entries);
        }
        if let Some(refs) = cfg["reference_repos"].as_array() {
            for item in refs {
                if let Some(raw) = item.as_str() {
                    if raw.contains("://") {
                        Self::push_ref_url(
                            raw,
                            &mut hosts,
                            &mut repos,
                            &mut paths,
                            &mut short_map,
                            &mut entries,
                        );
                    } else {
                        Self::push_folder(raw, home, &mut paths, &mut entries);
                    }
                }
            }
        }
        if let Some(home_dir) = home {
            if let Some(home_str) = Self::clean_path(&home_dir.to_string_lossy()) {
                Self::assign_path(&home_str, &mut paths, &mut entries);
            }
            if let Some(base) = home_dir
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| name.len() >= 2)
            {
                if !entries.iter().any(|item| item.needle == base) {
                    entries.push(Entry {
                        needle: base.to_string(),
                        stand_in: "user-1".to_string(),
                        kind: Kind::Word,
                    });
                }
            }
        }

        entries.sort_by(|a, b| {
            b.needle
                .len()
                .cmp(&a.needle.len())
                .then_with(|| a.needle.cmp(&b.needle))
        });
        let mut seen = Vec::<String>::new();
        entries.retain(|item| {
            if seen.contains(&item.needle) {
                false
            } else {
                seen.push(item.needle.clone());
                true
            }
        });

        let mut short_repos: Vec<ShortRepo> = short_map
            .into_iter()
            .map(|(needle, stand_in)| ShortRepo { needle, stand_in })
            .collect();
        short_repos.sort_by(|a, b| {
            b.needle
                .len()
                .cmp(&a.needle.len())
                .then_with(|| a.needle.cmp(&b.needle))
        });

        Self {
            entries,
            short_repos,
            tickets: BTreeMap::new(),
        }
    }

    fn next_stand_in(prefix: &str, key: &str, map: &mut BTreeMap<String, String>) -> String {
        if let Some(existing) = map.get(key) {
            return existing.clone();
        }
        let stand_in = format!("{prefix}-{}", map.len() + 1);
        map.insert(key.to_string(), stand_in.clone());
        stand_in
    }

    fn extract_host(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        let after_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
        let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
        let without_user = authority
            .rsplit_once('@')
            .map_or(authority, |(_, right)| right);
        let host = without_user
            .split(':')
            .next()
            .unwrap_or("")
            .trim_end_matches('/');
        if host.is_empty() || host.eq_ignore_ascii_case("github.com") {
            None
        } else {
            Some(host.to_string())
        }
    }

    fn push_host(raw: &str, hosts: &mut BTreeMap<String, String>, entries: &mut Vec<Entry>) {
        let Some(extracted) = Self::extract_host(raw) else {
            return;
        };
        let stand_in = Self::next_stand_in("host", &extracted, hosts);
        entries.push(Entry {
            needle: extracted,
            stand_in,
            kind: Kind::Host,
        });
    }

    fn push_word(
        prefix: &str,
        raw: &str,
        map: &mut BTreeMap<String, String>,
        entries: &mut Vec<Entry>,
    ) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        let stand_in = Self::next_stand_in(prefix, trimmed, map);
        entries.push(Entry {
            needle: trimmed.to_string(),
            stand_in,
            kind: Kind::Word,
        });
    }

    fn push_repo(
        raw_slug: &str,
        raw_short: Option<&str>,
        repos: &mut BTreeMap<String, String>,
        short_map: &mut BTreeMap<String, String>,
        entries: &mut Vec<Entry>,
    ) -> String {
        let trimmed = raw_slug.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let stand_in = Self::next_stand_in("repo", trimmed, repos);
        if trimmed.contains('/') {
            entries.push(Entry {
                needle: trimmed.to_string(),
                stand_in: stand_in.clone(),
                kind: Kind::SlugOrPath,
            });
            if let Some((_, tail)) = trimmed.rsplit_once('/') {
                if !tail.is_empty() {
                    short_map
                        .entry(tail.to_string())
                        .or_insert_with(|| stand_in.clone());
                }
            }
        } else {
            short_map
                .entry(trimmed.to_string())
                .or_insert_with(|| stand_in.clone());
        }
        if let Some(short) = raw_short.map(str::trim).filter(|s| !s.is_empty()) {
            short_map
                .entry(short.to_string())
                .or_insert_with(|| stand_in.clone());
        }
        stand_in
    }

    fn push_repo_ref(
        raw_ref: &str,
        repos: &mut BTreeMap<String, String>,
        short_map: &mut BTreeMap<String, String>,
        entries: &mut Vec<Entry>,
    ) {
        let trimmed = raw_ref.trim();
        if trimmed.is_empty() {
            return;
        }
        if trimmed.contains('/') {
            Self::push_repo(trimmed, None, repos, short_map, entries);
        } else if !short_map.contains_key(trimmed) {
            let stand_in = Self::next_stand_in("repo", trimmed, repos);
            short_map.insert(trimmed.to_string(), stand_in);
        }
    }

    fn clean_path(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let clean = if trimmed == "/" {
            trimmed
        } else {
            trimmed.trim_end_matches('/')
        };
        if clean.is_empty() {
            None
        } else {
            Some(clean.to_string())
        }
    }

    fn assign_path(
        clean: &str,
        paths: &mut BTreeMap<String, String>,
        entries: &mut Vec<Entry>,
    ) -> String {
        let stand_in = Self::next_stand_in("path", clean, paths);
        entries.push(Entry {
            needle: clean.to_string(),
            stand_in: stand_in.clone(),
            kind: Kind::SlugOrPath,
        });
        stand_in
    }

    fn push_folder(
        raw: &str,
        home: Option<&Path>,
        paths: &mut BTreeMap<String, String>,
        entries: &mut Vec<Entry>,
    ) {
        let Some(clean) = Self::clean_path(raw) else {
            return;
        };
        let stand_in = Self::assign_path(&clean, paths, entries);
        let Some(home_str) = home.and_then(|dir| Self::clean_path(&dir.to_string_lossy())) else {
            return;
        };
        if clean == "~" {
            entries.push(Entry {
                needle: home_str,
                stand_in,
                kind: Kind::SlugOrPath,
            });
        } else if let Some(rest) = clean.strip_prefix("~/") {
            entries.push(Entry {
                needle: format!("{home_str}/{rest}"),
                stand_in,
                kind: Kind::SlugOrPath,
            });
        } else if let Some(rest) = clean.strip_prefix(&format!("{home_str}/")) {
            entries.push(Entry {
                needle: format!("~/{rest}"),
                stand_in,
                kind: Kind::SlugOrPath,
            });
        }
    }

    fn push_ref_url(
        raw: &str,
        hosts: &mut BTreeMap<String, String>,
        repos: &mut BTreeMap<String, String>,
        paths: &mut BTreeMap<String, String>,
        short_map: &mut BTreeMap<String, String>,
        entries: &mut Vec<Entry>,
    ) {
        Self::push_host(raw, hosts, entries);
        let Some(clean) = Self::clean_path(raw) else {
            return;
        };
        let stand_in = Self::assign_path(&clean, paths, entries);
        let clean_no_query = clean
            .split(['?', '#'])
            .next()
            .unwrap_or(&clean)
            .trim_end_matches('/');
        if !clean_no_query.is_empty() && clean_no_query != clean {
            entries.push(Entry {
                needle: clean_no_query.to_string(),
                stand_in: stand_in.clone(),
                kind: Kind::SlugOrPath,
            });
        }
        let after_scheme = clean_no_query
            .split_once("://")
            .map_or(clean_no_query, |(_, rest)| rest);
        let path_trimmed = after_scheme
            .split_once('/')
            .map_or("", |(_, path)| path.trim_matches('/'));
        if path_trimmed.contains('/') {
            entries.push(Entry {
                needle: format!("/{path_trimmed}"),
                stand_in,
                kind: Kind::SlugOrPath,
            });
            let slug = path_trimmed.strip_suffix(".git").unwrap_or(path_trimmed);
            if slug.split('/').filter(|seg| !seg.is_empty()).count() == 2 {
                Self::push_repo(slug, None, repos, short_map, entries);
            }
        }
    }

    pub fn text(&mut self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut i = 0;
        while i < input.len() {
            if let Some((advance, stand_in)) = self.match_at(input, i) {
                out.push_str(&stand_in);
                i += advance;
                continue;
            }
            let Some(ch) = input[i..].chars().next() else {
                break;
            };
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn match_at(&mut self, input: &str, at: usize) -> Option<(usize, String)> {
        let prev = input[..at].chars().next_back();
        let rest = &input[at..];
        for item in &self.entries {
            if rest.starts_with(&item.needle) {
                let next = rest[item.needle.len()..].chars().next();
                if Self::boundary_ok(item.kind, prev, next) {
                    return Some((item.needle.len(), item.stand_in.clone()));
                }
            }
        }
        if !prev.is_some_and(Self::is_word_char) {
            for short in &self.short_repos {
                if rest.starts_with(&short.needle)
                    && Self::followed_by_pr_number(&rest[short.needle.len()..])
                {
                    return Some((short.needle.len(), short.stand_in.clone()));
                }
            }
        }
        if !prev.is_some_and(Self::is_ticket_neighbor) {
            if let Some((key, end_rel)) = Self::ticket_at(rest) {
                let next = rest[end_rel..].chars().next();
                if !next.is_some_and(Self::is_ticket_neighbor) {
                    let stand_in = Self::next_stand_in("TICKET", key, &mut self.tickets);
                    return Some((end_rel, stand_in));
                }
            }
        }
        None
    }

    fn is_host_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '-'
    }

    fn is_word_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
    }

    fn is_ticket_neighbor(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '_'
    }

    fn boundary_ok(kind: Kind, prev: Option<char>, next: Option<char>) -> bool {
        match kind {
            Kind::Host => {
                !prev.is_some_and(Self::is_host_char) && !next.is_some_and(Self::is_host_char)
            }
            Kind::SlugOrPath | Kind::Word => {
                !prev.is_some_and(Self::is_word_char) && !next.is_some_and(Self::is_word_char)
            }
        }
    }

    fn followed_by_pr_number(tail: &str) -> bool {
        let rest = tail.strip_prefix(' ').unwrap_or(tail);
        rest.strip_prefix('#')
            .is_some_and(|after| after.chars().next().is_some_and(|c| c.is_ascii_digit()))
    }

    fn ticket_at(text: &str) -> Option<(&str, usize)> {
        let bytes = text.as_bytes();
        let mut p = 0;
        while p < bytes.len() && bytes[p].is_ascii_uppercase() {
            p += 1;
        }
        if !(2..=10).contains(&p) || bytes.get(p) != Some(&b'-') {
            return None;
        }
        let mut d = p + 1;
        while d < bytes.len() && bytes[d].is_ascii_digit() {
            d += 1;
        }
        if d == p + 1 {
            return None;
        }
        let prefix = &text[..p];
        if Self::SKIP_PREFIXES.contains(&prefix) {
            return None;
        }
        Some((&text[..d], d))
    }

    pub fn json_text(&mut self, raw: &str, pretty: bool) -> String {
        if raw.trim().is_empty() {
            return String::new();
        }
        let Ok(mut value) = serde_json::from_str::<Value>(raw) else {
            let redacted = Redact(raw).text();
            return self.text(&redacted);
        };
        self.mask_value(&mut value, None, None);
        let serialized = if pretty {
            serde_json::to_string_pretty(&value)
        } else {
            serde_json::to_string(&value)
        };
        serialized.unwrap_or_else(|_| {
            let redacted = Redact(raw).text();
            self.text(&redacted)
        })
    }

    fn mask_value(&mut self, value: &mut Value, section: Option<&str>, field: Option<&str>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map.iter_mut() {
                    let next_section = if child.is_array() {
                        Some(key.as_str())
                    } else {
                        section
                    };
                    self.mask_value(child, next_section, Some(key.as_str()));
                }
            }
            Value::Array(items) => {
                for item in items.iter_mut() {
                    self.mask_value(item, section, None);
                }
            }
            Value::String(text) => {
                if field.is_some_and(Redact::is_secret_key) {
                    if !text.is_empty() {
                        *text = Redact::BLANK.to_string();
                    }
                    return;
                }
                let short_field = matches!(
                    (section, field),
                    (Some("rules" | "environments" | "errors"), Some("repo"))
                        | (Some("repos"), Some("name"))
                );
                if short_field {
                    if let Some(found) = self.short_repos.iter().find(|short| short.needle == *text)
                    {
                        *text = found.stand_in.clone();
                        return;
                    }
                }
                let redacted = Redact(text).text();
                *text = self.text(&redacted);
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}
