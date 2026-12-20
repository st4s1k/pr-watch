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

#[derive(Default)]
struct MaskBuilder {
    hosts: BTreeMap<String, String>,
    repos: BTreeMap<String, String>,
    logins: BTreeMap<String, String>,
    paths: BTreeMap<String, String>,
    short_map: BTreeMap<String, String>,
    entries: Vec<Entry>,
}

impl MaskBuilder {
    fn add_host_opt(&mut self, raw: Option<&str>) {
        if let Some(raw) = raw {
            self.push_host(raw);
        }
    }

    fn add_login_opt(&mut self, raw: Option<&str>) {
        if let Some(raw) = raw {
            self.push_login(raw);
        }
    }

    fn add_folder_opt(&mut self, raw: Option<&str>, home: Option<&Path>) {
        if let Some(raw) = raw {
            self.push_folder(raw, home);
        }
    }

    fn add_repos(&mut self, value: &Value, home: Option<&Path>) {
        let Some(list) = value.as_array() else {
            return;
        };
        for entry in list {
            self.add_host_opt(entry["host"].as_str());
            self.add_login_opt(entry["me"].as_str());
            if let Some(raw) = entry["repo"].as_str() {
                self.push_repo(raw, entry["name"].as_str());
            }
            self.add_environments(&entry["environments"]);
            self.add_folder_opt(entry["folder"].as_str(), home);
        }
    }

    fn add_environments(&mut self, value: &Value) {
        let Some(envs) = value.as_array() else {
            return;
        };
        for env in envs {
            if let Some(raw) = env["repo"].as_str() {
                self.push_repo_ref(raw);
            }
        }
    }

    fn add_groups(&mut self, value: &Value) {
        let Some(groups) = value.as_object() else {
            return;
        };
        for members in groups.values().filter_map(Value::as_array) {
            for raw in members.iter().filter_map(Value::as_str) {
                self.push_login(raw);
            }
        }
    }

    fn add_rules(&mut self, value: &Value) {
        let Some(rules) = value.as_array() else {
            return;
        };
        for rule in rules {
            self.add_login_opt(rule["author"].as_str());
            if let Some(raw) = rule["repo"].as_str() {
                self.push_repo_ref(raw);
            }
        }
    }

    fn add_reference_repos(&mut self, value: &Value, home: Option<&Path>) {
        let Some(refs) = value.as_array() else {
            return;
        };
        for raw in refs.iter().filter_map(Value::as_str) {
            if raw.contains("://") {
                self.push_ref_url(raw);
            } else {
                self.push_folder(raw, home);
            }
        }
    }

    fn add_home(&mut self, home: Option<&Path>) {
        let Some(home_dir) = home else {
            return;
        };
        if let Some(home_str) = Self::clean_path(&home_dir.to_string_lossy()) {
            self.assign_path(&home_str);
        }
        let Some(base) = home_dir
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| name.len() >= 2)
        else {
            return;
        };
        if !self.entries.iter().any(|item| item.needle == base) {
            self.entries.push(Entry {
                needle: base.to_string(),
                stand_in: "user-1".to_string(),
                kind: Kind::Word,
            });
        }
    }

    fn finish(mut self) -> BundleMask {
        self.entries.sort_by(|a, b| {
            b.needle
                .len()
                .cmp(&a.needle.len())
                .then_with(|| a.needle.cmp(&b.needle))
        });
        self.entries.dedup_by(|a, b| a.needle == b.needle);

        let mut short_repos: Vec<ShortRepo> = self
            .short_map
            .into_iter()
            .map(|(needle, stand_in)| ShortRepo { needle, stand_in })
            .collect();
        short_repos.sort_by(|a, b| {
            b.needle
                .len()
                .cmp(&a.needle.len())
                .then_with(|| a.needle.cmp(&b.needle))
        });

        BundleMask {
            entries: self.entries,
            short_repos,
            tickets: BTreeMap::new(),
        }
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

    fn push_host(&mut self, raw: &str) {
        let Some(extracted) = Self::extract_host(raw) else {
            return;
        };
        let stand_in = BundleMask::next_stand_in("host", &extracted, &mut self.hosts);
        self.entries.push(Entry {
            needle: extracted,
            stand_in,
            kind: Kind::Host,
        });
    }

    fn push_login(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        let stand_in = BundleMask::next_stand_in("login", trimmed, &mut self.logins);
        self.entries.push(Entry {
            needle: trimmed.to_string(),
            stand_in,
            kind: Kind::Word,
        });
    }

    fn push_repo(&mut self, raw_slug: &str, raw_short: Option<&str>) {
        let trimmed = raw_slug.trim();
        if trimmed.is_empty() {
            return;
        }
        let stand_in = BundleMask::next_stand_in("repo", trimmed, &mut self.repos);
        if trimmed.contains('/') {
            self.entries.push(Entry {
                needle: trimmed.to_string(),
                stand_in: stand_in.clone(),
                kind: Kind::SlugOrPath,
            });
            if let Some((_, tail)) = trimmed.rsplit_once('/') {
                if !tail.is_empty() {
                    self.short_map
                        .entry(tail.to_string())
                        .or_insert_with(|| stand_in.clone());
                }
            }
        } else {
            self.short_map
                .entry(trimmed.to_string())
                .or_insert_with(|| stand_in.clone());
        }
        if let Some(short) = raw_short.map(str::trim).filter(|s| !s.is_empty()) {
            self.short_map
                .entry(short.to_string())
                .or_insert_with(|| stand_in.clone());
        }
    }

    fn push_repo_ref(&mut self, raw_ref: &str) {
        let trimmed = raw_ref.trim();
        if trimmed.is_empty() {
            return;
        }
        if trimmed.contains('/') {
            self.push_repo(trimmed, None);
        } else if !self.short_map.contains_key(trimmed) {
            let stand_in = BundleMask::next_stand_in("repo", trimmed, &mut self.repos);
            self.short_map.insert(trimmed.to_string(), stand_in);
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

    fn assign_path(&mut self, clean: &str) -> String {
        let stand_in = BundleMask::next_stand_in("path", clean, &mut self.paths);
        self.entries.push(Entry {
            needle: clean.to_string(),
            stand_in: stand_in.clone(),
            kind: Kind::SlugOrPath,
        });
        stand_in
    }

    fn push_folder(&mut self, raw: &str, home: Option<&Path>) {
        let Some(clean) = Self::clean_path(raw) else {
            return;
        };
        let stand_in = self.assign_path(&clean);
        let Some(home_str) = home.and_then(|dir| Self::clean_path(&dir.to_string_lossy())) else {
            return;
        };
        if clean == "~" {
            self.entries.push(Entry {
                needle: home_str,
                stand_in,
                kind: Kind::SlugOrPath,
            });
        } else if let Some(rest) = clean.strip_prefix("~/") {
            self.entries.push(Entry {
                needle: format!("{home_str}/{rest}"),
                stand_in,
                kind: Kind::SlugOrPath,
            });
        } else if let Some(rest) = clean.strip_prefix(&format!("{home_str}/")) {
            self.entries.push(Entry {
                needle: format!("~/{rest}"),
                stand_in,
                kind: Kind::SlugOrPath,
            });
        }
    }

    fn push_ref_url(&mut self, raw: &str) {
        self.push_host(raw);
        let Some(clean) = Self::clean_path(raw) else {
            return;
        };
        let stand_in = self.assign_path(&clean);
        let clean_no_query = clean
            .split(['?', '#'])
            .next()
            .unwrap_or(&clean)
            .trim_end_matches('/');
        if !clean_no_query.is_empty() && clean_no_query != clean {
            self.entries.push(Entry {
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
            self.entries.push(Entry {
                needle: format!("/{path_trimmed}"),
                stand_in,
                kind: Kind::SlugOrPath,
            });
            let slug = path_trimmed.strip_suffix(".git").unwrap_or(path_trimmed);
            if slug.split('/').filter(|seg| !seg.is_empty()).count() == 2 {
                self.push_repo(slug, None);
            }
        }
    }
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
        let mut builder = MaskBuilder::default();
        builder.add_host_opt(cfg["github_host"].as_str());
        builder.add_host_opt(cfg["jira_site"].as_str());
        builder.add_repos(&cfg["repos"], home);
        builder.add_login_opt(cfg["me"].as_str());
        builder.add_groups(&cfg["groups"]);
        builder.add_rules(&cfg["rules"]);
        builder.add_folder_opt(cfg["tickets_dir"].as_str(), home);
        builder.add_reference_repos(&cfg["reference_repos"], home);
        builder.add_home(home);
        builder.finish()
    }

    fn next_stand_in(prefix: &str, key: &str, map: &mut BTreeMap<String, String>) -> String {
        if let Some(existing) = map.get(key) {
            return existing.clone();
        }
        let stand_in = format!("{prefix}-{}", map.len() + 1);
        map.insert(key.to_string(), stand_in.clone());
        stand_in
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
