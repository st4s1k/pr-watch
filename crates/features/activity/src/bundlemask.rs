use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

use prw_core::redact::Redact;
use prw_errors::{Message, Record, ReferenceSource};
use prw_types::hostpath::HostPath;
use prw_types::System;
use serde_json::Value;

use crate::firstbyte::{ByFirstByte, Needle};
use crate::maskbuilder::MaskBuilder;
use crate::nameplace::{NameOf, NamePlace};
use crate::repofield::RepoField;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Host,
    SlugOrPath,
    Word,
    UnderAnyHome,
}

pub(crate) struct Entry {
    pub(crate) needle: String,
    pub(crate) stand_in: String,
    pub(crate) kind: Kind,
}

impl Needle for Entry {
    fn needle(&self) -> &str {
        &self.needle
    }
}

pub(crate) struct Name {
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

    pub(crate) fn longest_first(names: BTreeMap<String, String>) -> ByFirstByte<Name> {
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

    pub(crate) fn new(
        entries: ByFirstByte<Entry>,
        short_repos: ByFirstByte<Name>,
        reference_names: ByFirstByte<Name>,
        repos: BTreeMap<String, String>,
        paths: BTreeMap<String, String>,
    ) -> Self {
        Self {
            entries,
            short_repos,
            reference_names,
            repos,
            paths,
            tickets: BTreeMap::new(),
        }
    }

    pub fn from_config(cfg: &Value, home: Option<&Path>) -> Self {
        let mut builder = MaskBuilder::default();
        for key in ["github_host", "jira_site"] {
            if let Some(raw) = cfg[key].as_str() {
                builder.push_host(raw);
            }
        }
        builder.add_repos(&cfg["repos"], home);
        if let Some(raw) = cfg["me"].as_str() {
            builder.push_login(raw);
        }
        builder.add_groups(&cfg["groups"]);
        builder.add_rules(&cfg["rules"]);
        if let Some(raw) = cfg["tickets_dir"].as_str() {
            builder.push_folder(raw, home);
        }
        builder.add_reference_repos(&cfg["reference_repos"], home);
        builder.add_home(home);
        builder.finish()
    }

    pub(crate) fn next_stand_in(
        prefix: &str,
        key: &str,
        map: &mut BTreeMap<String, String>,
    ) -> String {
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
        if let Some(raw) = NamePlace::settings_name_value(before, rest) {
            return Some((raw.len(), self.repo_stand_in(raw)));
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
        if record.source == "tickets:branches" {
            record.detail = record.detail.map(|detail| {
                detail
                    .lines()
                    .map(|line| match line.split_once(": ") {
                        Some((repo, why)) => format!("{}: {why}", self.repo_stand_in(repo)),
                        None => line.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            return record;
        }
        let Some(name) = ReferenceSource::of(&record.source).map(|source| source.name.to_string())
        else {
            return record;
        };
        let stand_in = self.reference_stand_in(&name, record.detail.as_deref());
        record.message = self.reference_message(&record.message, &name, &stand_in);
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
        let kept = Message(name).kept();
        let kept_colon = Message(&format!("{name}:")).kept();
        let (lead, why) = message
            .strip_prefix(&kept_colon)
            .map(|why| {
                let lead = if kept_colon.ends_with(':') {
                    format!("{stand_in}:")
                } else {
                    stand_in.to_string()
                };
                (lead, why)
            })
            .or_else(|| {
                message
                    .strip_prefix(&kept)
                    .map(|why| (stand_in.to_string(), why))
            })
            .unwrap_or((String::new(), message));
        let last_part = HostPath::name(System::current(), &kept);
        let why = [kept.as_str(), last_part]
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
