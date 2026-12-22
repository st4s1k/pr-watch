use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

use prw_core::redact::Redact;
use prw_errors::{Message, Record, ReferenceSource};
use prw_types::hostpath::HostPath;
use prw_types::sessionid::SessionId;
use prw_types::System;
use serde_json::Value;

use crate::firstbyte::{ByFirstByte, Needle};
use crate::nameplace::{NameOf, NamePlace};
use crate::repofield::RepoField;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Host,
    SlugOrPath,
    Word,
    UnderAnyHome,
}

struct Entry {
    needle: String,
    stand_in: String,
    kind: Kind,
}

impl Needle for Entry {
    fn needle(&self) -> &str {
        &self.needle
    }
}

struct Name {
    needle: String,
    stand_in: String,
}

impl Needle for Name {
    fn needle(&self) -> &str {
        &self.needle
    }
}

impl Name {
    fn is_word_or_number(&self) -> bool {
        !self.needle.contains(char::is_alphabetic)
            || !self
                .needle
                .contains(|c: char| matches!(c, '-' | '_' | '.') || c.is_ascii_digit())
    }

    fn longest_first(names: BTreeMap<String, String>) -> ByFirstByte<Name> {
        let mut names: Vec<Name> = names
            .into_iter()
            .map(|(needle, stand_in)| Name { needle, stand_in })
            .collect();
        names.sort_by_key(|name| Reverse(name.needle.len()));
        ByFirstByte::of(names)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    FreeReference,
    FreeRepo,
    Ticket,
    Entry,
    PlacedOther,
    Placed,
}

struct Found<'a> {
    length: usize,
    rank: Rank,
    stand_in: StandIn<'a>,
}

enum StandIn<'a> {
    Known(&'a str),
    Ticket,
}

#[derive(Default)]
struct MaskBuilder {
    hosts: BTreeMap<String, String>,
    repos: BTreeMap<String, String>,
    logins: BTreeMap<String, String>,
    paths: BTreeMap<String, String>,
    short_map: BTreeMap<String, String>,
    reference_map: BTreeMap<String, String>,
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
            } else if let Some(stand_in) = self.push_folder(raw, home) {
                self.push_reference_names(raw, &stand_in);
            }
        }
    }

    fn push_reference_names(&mut self, folder: &str, stand_in: &str) {
        let system = System::current();
        let folder = folder.trim();
        for size in 1..=HostPath::parts(system, folder).len() {
            self.reference_map
                .entry(HostPath::last(system, folder, size))
                .or_insert_with(|| stand_in.to_string());
        }
    }

    fn add_session_forms(&mut self) {
        for (name, stand_in) in self.short_map.clone() {
            for form in [SessionId::repo_part(&name), SessionId::part(&name)] {
                self.short_map
                    .entry(form)
                    .or_insert_with(|| stand_in.clone());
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
        self.add_session_forms();
        self.entries.sort_by(|a, b| {
            b.needle
                .len()
                .cmp(&a.needle.len())
                .then_with(|| a.needle.cmp(&b.needle))
                .then_with(|| (a.kind == Kind::UnderAnyHome).cmp(&(b.kind == Kind::UnderAnyHome)))
        });
        self.entries.dedup_by(|a, b| a.needle == b.needle);

        BundleMask {
            entries: ByFirstByte::of(self.entries),
            short_repos: Name::longest_first(self.short_map),
            reference_names: Name::longest_first(self.reference_map),
            repos: self.repos,
            paths: self.paths,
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

    fn push_folder(&mut self, raw: &str, home: Option<&Path>) -> Option<String> {
        let clean = Self::clean_path(raw)?;
        let stand_in = self.assign_path(&clean);
        let other_form = match home.and_then(|dir| Self::clean_path(&dir.to_string_lossy())) {
            Some(home) => {
                Self::other_home_form(&clean, &home).map(|needle| (needle, Kind::SlugOrPath))
            }
            None => HostPath::strip_home(System::current(), &clean)
                .map(|rest| (rest.to_string(), Kind::UnderAnyHome)),
        };
        if let Some((needle, kind)) = other_form {
            self.entries.push(Entry {
                needle,
                stand_in: stand_in.clone(),
                kind,
            });
        }
        Some(stand_in)
    }

    fn other_home_form(folder: &str, home: &str) -> Option<String> {
        if folder == "~" {
            return Some(home.to_string());
        }
        if let Some(rest) = HostPath::strip_home(System::current(), folder) {
            return Some(format!("{home}/{rest}"));
        }
        let rest = folder.strip_prefix(home)?.strip_prefix('/')?;
        Some(format!("~/{rest}"))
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
    entries: ByFirstByte<Entry>,
    short_repos: ByFirstByte<Name>,
    reference_names: ByFirstByte<Name>,
    repos: BTreeMap<String, String>,
    paths: BTreeMap<String, String>,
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
        let (before, rest) = input.split_at(at);
        if let Some(field) = RepoField::at(before, rest) {
            return Some((field.raw.len(), self.repo_stand_in(&field.value())));
        }
        let Found {
            length, stand_in, ..
        } = self.longest_at(before, rest)?;
        let stand_in = match stand_in {
            StandIn::Known(stand_in) => stand_in.to_string(),
            StandIn::Ticket => Self::next_stand_in("TICKET", &rest[..length], &mut self.tickets),
        };
        Some((length, stand_in))
    }

    fn longest_at(&self, before: &str, rest: &str) -> Option<Found<'_>> {
        let prev = before.chars().next_back();
        let entry = self
            .entries
            .starting(rest)
            .find(|(item, tail)| Self::boundary_ok(item.kind, prev, tail.chars().next()))
            .map(|(item, _)| Found {
                length: item.needle.len(),
                rank: Rank::Entry,
                stand_in: StandIn::Known(&item.stand_in),
            });
        if prev.is_some_and(Self::is_ticket_neighbor) {
            return entry;
        }
        let ticket = Self::ticket_at(rest).map(|key| Found {
            length: key.len(),
            rank: Rank::Ticket,
            stand_in: StandIn::Ticket,
        });
        let repos = self.short_repos.starting(rest);
        let references = self.reference_names.starting(rest);
        repos
            .map(|(name, after)| (NameOf::Repo, name, after))
            .chain(references.map(|(name, after)| (NameOf::Reference, name, after)))
            .filter_map(|(kind, name, after)| {
                Some(Found {
                    length: name.needle.len(),
                    rank: Self::name_rank(kind, name, before, after)?,
                    stand_in: StandIn::Known(&name.stand_in),
                })
            })
            .chain(ticket)
            .chain(entry)
            .max_by_key(|found| (found.length, found.rank))
    }

    fn name_rank(kind: NameOf, name: &Name, before: &str, after: &str) -> Option<Rank> {
        let whole = !before.ends_with(Self::is_word_char) && !after.starts_with(Self::is_word_char);
        let place = NamePlace {
            before,
            name: &name.needle,
            after,
        };
        if let Some(holds) = whole.then(|| place.holds()).flatten() {
            return Some(if holds == kind {
                Rank::Placed
            } else {
                Rank::PlacedOther
            });
        }
        let stands_alone = whole && !name.is_word_or_number();
        match kind {
            NameOf::Reference => stands_alone.then_some(Rank::FreeReference),
            NameOf::Repo => {
                (stands_alone || Self::beside_a_number(before, after)).then_some(Rank::FreeRepo)
            }
        }
    }

    fn beside_a_number(before: &str, after: &str) -> bool {
        Self::followed_by_dashed_number(after)
            || Self::followed_by_dashed_ticket(after)
            || (!before.ends_with('-') && Self::followed_by_pr_number(after))
            || (!after.starts_with(Self::is_ticket_neighbor)
                && Self::ends_with_ticket_and_dash(before))
    }

    fn repo_stand_in(&mut self, value: &str) -> String {
        let value = value.trim();
        if value.is_empty() || self.is_stand_in(value) {
            return value.to_string();
        }
        let slug = self
            .entries
            .whole(value)
            .filter(|entry| entry.kind == Kind::SlugOrPath)
            .map(|entry| &entry.stand_in);
        let name = || {
            self.short_repos
                .whole(value)
                .or_else(|| self.reference_names.whole(value))
                .map(|name| &name.stand_in)
        };
        if let Some(stand_in) = slug.or_else(name) {
            return stand_in.clone();
        }
        Self::next_stand_in("repo", value, &mut self.repos)
    }

    fn is_stand_in(&self, value: &str) -> bool {
        self.repos
            .values()
            .chain(self.paths.values())
            .any(|stand_in| stand_in == value)
    }

    fn is_host_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '-'
    }

    pub(crate) fn is_word_char(c: char) -> bool {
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
            Kind::UnderAnyHome => {
                matches!(prev, Some('/' | '\\')) && !next.is_some_and(Self::is_word_char)
            }
        }
    }

    fn followed_by_pr_number(tail: &str) -> bool {
        [" PR ", " #", "#"]
            .iter()
            .filter_map(|words| tail.strip_prefix(words))
            .any(|number| number.starts_with(|c: char| c.is_ascii_digit()))
    }

    fn followed_by_dashed_number(tail: &str) -> bool {
        tail.strip_prefix('-').is_some_and(|number| {
            let after = number.trim_start_matches(|c: char| c.is_ascii_digit());
            after.len() < number.len() && !after.starts_with(char::is_alphanumeric)
        })
    }

    fn followed_by_dashed_ticket(tail: &str) -> bool {
        tail.strip_prefix('-')
            .is_some_and(|rest| Self::ticket_at(rest).is_some())
    }

    fn ends_with_ticket_and_dash(before: &str) -> bool {
        let Some(text) = before.strip_suffix('-') else {
            return false;
        };
        let project = text
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end_matches('-');
        let start = project
            .trim_end_matches(|c: char| c.is_ascii_uppercase())
            .len();
        !text[..start].ends_with(Self::is_ticket_neighbor)
            && Self::ticket_at(&text[start..]).is_some_and(|key| key.len() == text.len() - start)
    }

    fn ticket_at(text: &str) -> Option<&str> {
        let project_len = text.bytes().take_while(u8::is_ascii_uppercase).count();
        let (project, after) = text.split_at(project_len);
        if !(2..=10).contains(&project_len) || Self::SKIP_PREFIXES.contains(&project) {
            return None;
        }
        let number = after.strip_prefix('-')?;
        let digits = number.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || number[digits..].starts_with(Self::is_ticket_neighbor) {
            return None;
        }
        Some(&text[..project_len + 1 + digits])
    }

    pub fn error_record(&mut self, mut record: Record) -> Record {
        let Some(name) = ReferenceSource::of(&record.source).map(|source| source.name.to_string())
        else {
            return record;
        };
        let stand_in = self.reference_stand_in(&name, record.detail.as_deref());
        record.message = self.reference_message(&record.message, &Message(&name).kept(), &stand_in);
        record.source = ReferenceSource { name: &stand_in }.to_string();
        record.detail = record.detail.map(|_| stand_in.clone());
        record.repo = Some(stand_in);
        record
    }

    fn reference_stand_in(&mut self, name: &str, path: Option<&str>) -> String {
        let by_path = path
            .and_then(|path| self.entries.whole(path))
            .map(|entry| &entry.stand_in);
        let by_name = || self.reference_names.whole(name).map(|name| &name.stand_in);
        if let Some(stand_in) = by_path.or_else(by_name) {
            return stand_in.clone();
        }
        Self::next_stand_in("path", path.unwrap_or(name), &mut self.paths)
    }

    fn reference_message(&mut self, message: &str, name: &str, stand_in: &str) -> String {
        let (lead, why) = message
            .strip_prefix(name)
            .map_or(("", message), |why| (stand_in, why));
        let last_part = HostPath::name(System::current(), name);
        let why = [name, last_part]
            .into_iter()
            .fold(self.text(why), |why, word| {
                Self::with_word_replaced(&why, word, stand_in)
            });
        format!("{lead}{why}")
    }

    fn with_word_replaced(text: &str, word: &str, stand_in: &str) -> String {
        if word.is_empty() {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        for (at, _) in text.match_indices(word) {
            let end = at + word.len();
            let prev = text[..at].chars().next_back();
            if Self::boundary_ok(Kind::Word, prev, text[end..].chars().next()) {
                out.push_str(&text[copied..at]);
                out.push_str(stand_in);
                copied = end;
            }
        }
        out.push_str(&text[copied..]);
        out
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
                if field == Some("repo") || (section, field) == (Some("repos"), Some("name")) {
                    *text = self.repo_stand_in(text);
                    return;
                }
                let redacted = Redact(text).text();
                *text = self.text(&redacted);
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}
