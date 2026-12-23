use std::collections::BTreeMap;
use std::path::Path;

use prw_types::hostpath::HostPath;
use prw_types::sessionid::SessionId;
use prw_types::System;
use serde_json::Value;

use crate::bundlemask::{BundleMask, Entry, Kind, Name};
use crate::firstbyte::ByFirstByte;

#[derive(Default)]
pub(crate) struct MaskBuilder {
    hosts: BTreeMap<String, String>,
    repos: BTreeMap<String, String>,
    logins: BTreeMap<String, String>,
    paths: BTreeMap<String, String>,
    short_map: BTreeMap<String, String>,
    reference_map: BTreeMap<String, String>,
    entries: Vec<Entry>,
}

impl MaskBuilder {
    pub(crate) fn add_repos(&mut self, value: &Value, home: Option<&Path>) {
        let Some(list) = value.as_array() else {
            return;
        };
        for entry in list {
            if let Some(raw) = entry["host"].as_str() {
                self.push_host(raw);
            }
            if let Some(raw) = entry["me"].as_str() {
                self.push_login(raw);
            }
            if let Some(raw) = entry["repo"].as_str() {
                self.push_repo(raw, entry["name"].as_str());
            }
            self.add_environments(&entry["environments"]);
            if let Some(raw) = entry["folder"].as_str() {
                self.push_folder(raw, home);
            }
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

    pub(crate) fn add_groups(&mut self, value: &Value) {
        let Some(groups) = value.as_object() else {
            return;
        };
        for members in groups.values().filter_map(Value::as_array) {
            for raw in members.iter().filter_map(Value::as_str) {
                self.push_login(raw);
            }
        }
    }

    pub(crate) fn add_rules(&mut self, value: &Value) {
        let Some(rules) = value.as_array() else {
            return;
        };
        for rule in rules {
            if let Some(raw) = rule["author"].as_str() {
                self.push_login(raw);
            }
            if let Some(raw) = rule["repo"].as_str() {
                self.push_repo_ref(raw);
            }
        }
    }

    pub(crate) fn add_reference_repos(&mut self, value: &Value, home: Option<&Path>) {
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

    pub(crate) fn add_home(&mut self, home: Option<&Path>) {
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

    pub(crate) fn finish(mut self) -> BundleMask {
        self.add_session_forms();
        self.entries.sort_by(|a, b| {
            b.needle
                .len()
                .cmp(&a.needle.len())
                .then_with(|| {
                    a.needle
                        .to_ascii_lowercase()
                        .cmp(&b.needle.to_ascii_lowercase())
                })
                .then_with(|| (a.kind == Kind::UnderAnyHome).cmp(&(b.kind == Kind::UnderAnyHome)))
        });
        self.entries
            .dedup_by(|a, b| a.needle.eq_ignore_ascii_case(&b.needle));

        BundleMask::new(
            ByFirstByte::of(self.entries),
            Name::longest_first(self.short_map),
            Name::longest_first(self.reference_map),
            self.repos,
            self.paths,
        )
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

    pub(crate) fn push_host(&mut self, raw: &str) {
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

    pub(crate) fn push_login(&mut self, raw: &str) {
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

    pub(crate) fn push_folder(&mut self, raw: &str, home: Option<&Path>) -> Option<String> {
        let clean = Self::clean_path(raw)?;
        let stand_in = self.assign_path(&clean);
        if let Some(home) = home.and_then(|dir| Self::clean_path(&dir.to_string_lossy())) {
            for needle in Self::other_home_forms(&clean, &home) {
                self.entries.push(Entry {
                    needle,
                    stand_in: stand_in.clone(),
                    kind: Kind::SlugOrPath,
                });
            }
        } else if let Some(rest) = HostPath::strip_home(System::current(), &clean) {
            self.entries.push(Entry {
                needle: rest.to_string(),
                stand_in: stand_in.clone(),
                kind: Kind::UnderAnyHome,
            });
        }
        Some(stand_in)
    }

    fn other_home_forms(folder: &str, home: &str) -> Vec<String> {
        if folder == "~" {
            return vec![home.to_string()];
        }
        if let Some(rest) = HostPath::strip_home(System::current(), folder) {
            return vec![format!("{home}/{rest}"), format!("{home}\\{rest}")];
        }
        folder
            .strip_prefix(home)
            .and_then(|after| after.strip_prefix(['/', '\\']))
            .map(|rest| vec![format!("~/{rest}")])
            .unwrap_or_default()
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
