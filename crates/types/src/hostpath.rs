use std::path::{Component, Path, PathBuf, Prefix};

use crate::computer::Computer;
use crate::System;

pub struct HostPath;

impl HostPath {
    pub fn canonical(path: &Path) -> std::io::Result<PathBuf> {
        dunce::canonicalize(path)
    }

    pub fn canonical_or(path: &Path) -> PathBuf {
        Self::canonical(path).unwrap_or_else(|_| path.to_path_buf())
    }

    pub fn canonical_prefix(path: &Path) -> PathBuf {
        let mut rest = Vec::new();
        let mut head = path.to_path_buf();
        loop {
            if let Ok(real) = Self::canonical(&head) {
                return rest.iter().rev().fold(real, |p, part| p.join(part));
            }
            match (
                head.file_name().map(std::borrow::ToOwned::to_owned),
                head.parent(),
            ) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    head = parent.to_path_buf();
                }
                _ => return path.to_path_buf(),
            }
        }
    }

    pub fn holds_home(folder: &Path) -> bool {
        if folder.as_os_str().is_empty() {
            return true;
        }
        match Self::canonical(folder) {
            Ok(real) => {
                real.parent().is_none()
                    || Computer::user_dir()
                        .is_none_or(|home| Self::canonical_prefix(&home).starts_with(&real))
            }
            Err(why) => why.kind() != std::io::ErrorKind::NotFound,
        }
    }

    pub fn strip_verbatim(path: &str) -> String {
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{unc}")
        } else if let Some(rest) = path.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            path.to_string()
        }
    }

    pub fn to_slashes(path: &str) -> String {
        path.replace('\\', "/")
    }

    pub fn trim_end(system: System, path: &str) -> &str {
        match system {
            System::Mac | System::Linux => {
                let trimmed = path.trim_end_matches('/');
                if trimmed.is_empty() && !path.is_empty() {
                    "/"
                } else {
                    trimmed
                }
            }
            System::Windows => {
                let trimmed = path.trim_end_matches(['/', '\\']);
                if trimmed.is_empty() && !path.is_empty() {
                    return &path[..1];
                }
                let bytes = path.as_bytes();
                if trimmed.len() == 2
                    && bytes.len() >= 3
                    && bytes[0].is_ascii_alphabetic()
                    && bytes[1] == b':'
                    && matches!(bytes[2], b'/' | b'\\')
                {
                    return &path[..3];
                }
                trimmed
            }
        }
    }

    pub fn parts(system: System, path: &str) -> Vec<&str> {
        let trimmed = Self::trim_end(system, path);
        match system {
            System::Mac | System::Linux => trimmed.split('/').filter(|p| !p.is_empty()).collect(),
            System::Windows => trimmed
                .split(['/', '\\'])
                .filter(|p| !p.is_empty())
                .collect(),
        }
    }

    pub fn name(system: System, path: &str) -> &str {
        Self::parts(system, path)
            .into_iter()
            .next_back()
            .unwrap_or(path)
    }

    pub fn last(system: System, path: &str, count: usize) -> String {
        let all = Self::parts(system, path);
        if all.is_empty() {
            return path.to_string();
        }
        let start = all.len().saturating_sub(count);
        all[start..].join("/")
    }

    pub fn strip_home(system: System, path: &str) -> Option<&str> {
        match system {
            System::Mac | System::Linux => path.strip_prefix("~/"),
            System::Windows => path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")),
        }
    }

    pub fn expand_home(system: System, text: &str, home: Option<&Path>) -> PathBuf {
        let rest = if text == "~" {
            Some("")
        } else {
            Self::strip_home(system, text)
        };
        match (rest, home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(text),
        }
    }

    pub fn shorten_home(path: &Path, home: Option<&Path>) -> String {
        match home.and_then(|dir| path.strip_prefix(dir).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
            Some(rest) => format!("~/{}", Self::to_slashes(&rest.to_string_lossy())),
            None => path.to_string_lossy().into_owned(),
        }
    }

    pub fn short_home(path: &Path) -> String {
        Self::shorten_home(path, Computer::user_dir().as_deref())
    }

    pub fn is_whole(system: System, path: &str) -> bool {
        match system {
            System::Mac | System::Linux => path.starts_with('/') || path.starts_with("~/"),
            System::Windows => {
                if path.starts_with("~/") || path.starts_with("~\\") || Self::has_drive(path) {
                    return true;
                }
                if let Some(rest) = path.strip_prefix(r"\\") {
                    if let Some((server, after)) = rest.split_once('\\') {
                        return !server.is_empty() && !after.is_empty();
                    }
                }
                false
            }
        }
    }

    pub fn whole_path_hint(system: System) -> &'static str {
        match system {
            System::Windows => r"Write the file's whole path, from C:\ or ~/",
            System::Mac | System::Linux => "Write the file's whole path, from / or ~/",
        }
    }

    pub fn to_file_uri(system: System, path: &str) -> String {
        match system {
            System::Mac | System::Linux => format!("file://{path}"),
            System::Windows => {
                let clean = Self::strip_verbatim(path);
                if let Some(unc) = clean.strip_prefix(r"\\") {
                    format!("file://{}", Self::to_slashes(unc))
                } else if Self::has_drive(&clean) {
                    format!("file:///{}", Self::to_slashes(&clean))
                } else {
                    format!("file://{}", Self::to_slashes(&clean))
                }
            }
        }
    }

    pub fn from_file_uri(system: System, uri: &str) -> Option<String> {
        let rest = Self::strip_file_scheme(uri)?;
        if rest.starts_with("~/") || (system == System::Windows && rest.starts_with("~\\")) {
            return Some(rest.to_string());
        }
        match system {
            System::Mac | System::Linux => Some(rest.to_string()),
            System::Windows => {
                if let Some(after_slash) = rest.strip_prefix('/') {
                    if Self::has_drive(after_slash) {
                        return Some(after_slash.replace('/', "\\"));
                    }
                }
                if Self::has_drive(rest) {
                    return Some(rest.replace('/', "\\"));
                }
                if !rest.starts_with('/') && !rest.is_empty() {
                    return Some(format!(r"\\{}", rest.replace('/', "\\")));
                }
                Some(rest.to_string())
            }
        }
    }

    pub fn from_local_file_uri(system: System, uri: &str) -> Option<String> {
        let rest = Self::strip_file_scheme(uri)?;
        if rest.starts_with("~/") || (system == System::Windows && rest.starts_with("~\\")) {
            return Some(rest.to_string());
        }
        if system == System::Windows && Self::has_drive(rest) {
            return Some(rest.replace('/', "\\"));
        }
        let local = if rest.starts_with('/') {
            rest
        } else {
            let tail = rest
                .get(..9)
                .filter(|head| head.eq_ignore_ascii_case("localhost"))
                .map(|_| &rest[9..])?;
            tail.starts_with('/').then_some(tail)?
        };
        if Self::is_network_share_text(local) {
            return None;
        }
        match system {
            System::Mac | System::Linux => Some(local.to_string()),
            System::Windows => {
                let after_slash = local.strip_prefix('/')?;
                Self::has_drive(after_slash).then(|| after_slash.replace('/', "\\"))
            }
        }
    }

    pub fn is_network_share_text(path: &str) -> bool {
        let bytes = path.as_bytes();
        bytes.len() >= 2 && matches!(bytes[0], b'\\' | b'/') && matches!(bytes[1], b'\\' | b'/')
    }

    pub fn is_network_share_path(path: &Path) -> bool {
        let has_share_prefix = matches!(
            path.components().next(),
            Some(Component::Prefix(prefix))
                if matches!(
                    prefix.kind(),
                    Prefix::UNC(..) | Prefix::VerbatimUNC(..) | Prefix::DeviceNS(..)
                )
        );
        has_share_prefix || Self::is_network_share_text(&path.to_string_lossy())
    }

    fn strip_file_scheme(uri: &str) -> Option<&str> {
        let prefix = uri.get(..7)?;
        prefix.eq_ignore_ascii_case("file://").then(|| &uri[7..])
    }

    pub fn root_of(path: &Path) -> PathBuf {
        let mut root = PathBuf::new();
        for part in path.components() {
            match part {
                Component::Prefix(_) | Component::RootDir => root.push(part),
                _ => break,
            }
        }
        if root.as_os_str().is_empty() {
            PathBuf::from("/")
        } else {
            root
        }
    }

    pub fn strip_prefix_text(system: System, path: &str, base: &str) -> Option<Vec<String>> {
        let (path_root, path_parts) = Self::key_parts(system, path);
        let (base_root, base_parts) = Self::key_parts(system, base);
        if path_root != base_root || path_parts.len() < base_parts.len() {
            return None;
        }
        let matches = path_parts
            .iter()
            .zip(&base_parts)
            .all(|(a, b)| Self::part_eq(system, a, b));
        matches.then(|| path_parts[base_parts.len()..].to_vec())
    }

    pub fn same_for(system: System, a: &Path, b: &Path) -> bool {
        Self::strip_prefix_text(system, &a.to_string_lossy(), &b.to_string_lossy())
            .is_some_and(|rest| rest.is_empty())
    }

    pub fn is_under_for(system: System, path: &Path, base: &Path) -> bool {
        Self::strip_prefix_text(system, &path.to_string_lossy(), &base.to_string_lossy()).is_some()
    }

    pub fn strip_prefix_for(system: System, path: &Path, base: &Path) -> Option<PathBuf> {
        let rest =
            Self::strip_prefix_text(system, &path.to_string_lossy(), &base.to_string_lossy())?;
        Some(rest.into_iter().collect())
    }

    pub fn same(a: &Path, b: &Path) -> bool {
        let a = Self::canonical_prefix(a);
        let b = Self::canonical_prefix(b);
        Self::same_for(System::current(), &a, &b)
    }

    pub fn is_under(path: &Path, base: &Path) -> bool {
        let path = Self::canonical_prefix(path);
        let base = Self::canonical_prefix(base);
        Self::is_under_for(System::current(), &path, &base)
    }

    pub fn strip_prefix(path: &Path, base: &Path) -> Option<PathBuf> {
        let path = Self::canonical_prefix(path);
        let base = Self::canonical_prefix(base);
        Self::strip_prefix_for(System::current(), &path, &base)
    }

    fn has_drive(path: &str) -> bool {
        let bytes = path.as_bytes();
        bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/')
    }

    fn part_eq(system: System, a: &str, b: &str) -> bool {
        match system {
            System::Windows => a.eq_ignore_ascii_case(b),
            System::Mac | System::Linux => a == b,
        }
    }

    fn key_parts(system: System, raw: &str) -> (String, Vec<String>) {
        let clean = Self::strip_verbatim(raw);
        let split_win = |s: &str| {
            s.split(['/', '\\'])
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect()
        };
        match system {
            System::Windows => {
                if let Some(rest) = clean.strip_prefix(r"\\") {
                    ("unc".to_string(), split_win(rest))
                } else if Self::has_drive(&clean) {
                    let drive = clean.as_bytes()[0].to_ascii_lowercase() as char;
                    (format!("drive:{drive}"), split_win(&clean[3..]))
                } else if clean.starts_with(['/', '\\']) {
                    ("root".to_string(), split_win(&clean))
                } else {
                    ("rel".to_string(), split_win(&clean))
                }
            }
            System::Mac | System::Linux => {
                let parts = clean
                    .split('/')
                    .filter(|p| !p.is_empty())
                    .map(String::from)
                    .collect();
                let root = if clean.starts_with('/') {
                    "root"
                } else {
                    "rel"
                };
                (root.to_string(), parts)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/hostpath.rs"]
mod tests;
