use serde_json::Value;

use crate::cli::call::Call;
use crate::cli::globatom::GlobAtom;
use crate::cli::globerror::GlobError;

const MAX_BRACE_EXPANSIONS: usize = 64;

pub(crate) struct GlobPattern;

impl GlobPattern {
    pub(crate) fn claude_read(input: &Value, is_glob: bool) -> Call {
        match Self::collect_targets(input, is_glob) {
            Ok(mut paths) => match paths.len() {
                0 => Call::Read(".".into()),
                1 => Call::Read(paths.pop().unwrap_or_else(|| ".".into())),
                _ => Call::ReadMany(paths),
            },
            Err(err) => Call::Refused(err.to_string()),
        }
    }

    pub(crate) fn expand_against(pattern: &str, base: &str) -> Result<Vec<String>, GlobError> {
        let mut out = Vec::new();
        for branch in Self::expand_braces(pattern)? {
            for target in Self::branch_targets(&branch, base)? {
                if !out.contains(&target) {
                    out.push(target);
                }
            }
        }
        Ok(out)
    }

    fn collect_targets(input: &Value, is_glob: bool) -> Result<Vec<String>, GlobError> {
        let mut explicit_paths = Vec::new();
        for key in ["path", "file_path"] {
            let value = &input[key];
            if value.is_null() {
                continue;
            }
            let raw = value.as_str().ok_or(GlobError::NotString(key))?;
            if !raw.is_empty() && !explicit_paths.iter().any(|existing| existing == raw) {
                explicit_paths.push(raw.to_string());
            }
        }
        let bases = if explicit_paths.is_empty() {
            vec![".".to_string()]
        } else {
            explicit_paths.clone()
        };
        let keys: &[&str] = if is_glob {
            &["pattern", "glob"]
        } else {
            &["glob"]
        };
        let mut paths = Vec::new();
        if !explicit_paths.is_empty() || !is_glob {
            paths.extend(bases.iter().cloned());
        }
        for key in keys {
            let value = &input[*key];
            if value.is_null() {
                continue;
            }
            let raw = value.as_str().ok_or(GlobError::NotString(key))?;
            if raw.is_empty() {
                continue;
            }
            for base in &bases {
                for target in Self::expand_against(raw, base)? {
                    if !paths.contains(&target) {
                        paths.push(target);
                    }
                }
            }
        }
        if paths.is_empty() {
            paths.extend(bases);
        }
        Ok(paths)
    }

    fn expand_braces(pattern: &str) -> Result<Vec<String>, GlobError> {
        let mut out = vec![pattern.to_string()];
        let mut idx = 0;
        while idx < out.len() {
            let item = &out[idx];
            let Some(start) = item.find('{') else {
                if item.contains('}') {
                    return Err(GlobError::UnmatchedBraces(pattern.to_string()));
                }
                idx += 1;
                continue;
            };
            let bytes = item.as_bytes();
            let mut depth = 0usize;
            let mut part_start = start + 1;
            let mut parts = Vec::new();
            let mut end = None;
            for (pos, &b) in bytes.iter().enumerate().skip(start) {
                match b {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            parts.push(item[part_start..pos].to_string());
                            end = Some(pos);
                            break;
                        }
                    }
                    b',' if depth == 1 => {
                        parts.push(item[part_start..pos].to_string());
                        part_start = pos + 1;
                    }
                    _ => {}
                }
            }
            let Some(end) = end else {
                return Err(GlobError::UnmatchedBraces(pattern.to_string()));
            };
            let prefix = item[..start].to_string();
            let suffix = item[end + 1..].to_string();
            if out.len() - 1 + parts.len() > MAX_BRACE_EXPANSIONS {
                return Err(GlobError::TooManyBraces(pattern.to_string()));
            }
            out.swap_remove(idx);
            for part in parts {
                out.push(format!("{prefix}{part}{suffix}"));
            }
        }
        Ok(out)
    }

    fn branch_targets(branch: &str, base: &str) -> Result<Vec<String>, GlobError> {
        let trimmed = branch.trim_start_matches('!');
        if trimmed.is_empty() {
            return Ok(vec![base.to_string()]);
        }
        if GlobAtom::pattern_has_traversal(trimmed) {
            return Err(GlobError::ParentTraversal(branch.to_string()));
        }
        let (dir, tail) = Self::resolve_dir(trimmed, branch, base)?;
        let mut targets = vec![dir.clone()];
        if !cfg!(windows) && trimmed.contains('\\') {
            if let Some(alt_dir) = Self::resolve_backslash_dir(trimmed, base) {
                if !targets.contains(&alt_dir) {
                    targets.push(alt_dir);
                }
            }
        }
        let prefix_raw = &trimmed[..trimmed.len() - tail.len()];
        let tokens_target = Self::full_tokens_target(prefix_raw, base)
            .or_else(|| {
                GlobAtom::tokens_tail_suffix(tail).map(|suffix| Self::join_path(&dir, &suffix))
            })
            .or_else(|| Self::full_tokens_target(trimmed, base));
        if let Some(target) = tokens_target {
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        Ok(targets)
    }

    fn resolve_backslash_dir(trimmed: &str, base: &str) -> Option<String> {
        let dir = Self::split_raw_dir(trimmed).0?.replace('\\', "/");
        if trimmed.starts_with(['~', '/']) {
            Some(dir)
        } else if dir != "." {
            Some(Self::join_path(base, &dir))
        } else {
            Some(base.to_string())
        }
    }

    fn split_raw_dir(pattern: &str) -> (Option<&str>, &str) {
        let prefix = match pattern.find(['*', '?', '[']) {
            Some(at) => &pattern[..at],
            None => return (Some(pattern), ""),
        };
        let Some(pos) = prefix.rfind(['/', '\\']) else {
            return (None, pattern);
        };
        let dir = if pos == 0 {
            &prefix[..1]
        } else {
            &prefix[..=pos]
        };
        (Some(dir), &pattern[pos + 1..])
    }

    fn split_root<'a>(trimmed: &'a str, base: &'a str) -> (&'a str, &'a str) {
        if let Some(rest) = trimmed.strip_prefix('~') {
            return ("~", rest.trim_start_matches(['/', '\\']));
        }
        let bytes = trimmed.as_bytes();
        if bytes.len() >= 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes.get(2), Some(b'/' | b'\\'))
        {
            return (&trimmed[..3], trimmed[3..].trim_start_matches(['/', '\\']));
        }
        if trimmed.starts_with('\\') {
            return ("\\", trimmed.trim_start_matches('\\'));
        }
        if trimmed.starts_with('/') {
            return ("/", trimmed.trim_start_matches('/'));
        }
        (base, trimmed)
    }

    fn full_tokens_target(pattern: &str, base: &str) -> Option<String> {
        if !pattern.contains('\\') {
            return None;
        }
        let (root, rest) = Self::split_root(pattern, base);
        GlobAtom::tokens_tail_suffix(rest).map(|suffix| Self::join_path(root, &suffix))
    }

    fn resolve_dir<'a>(
        trimmed: &'a str,
        branch: &str,
        base: &str,
    ) -> Result<(String, &'a str), GlobError> {
        if let Some(rest) = trimmed.strip_prefix('~') {
            if !rest.is_empty() && !rest.starts_with(['/', '\\']) {
                return Err(GlobError::UserTilde(branch.to_string()));
            }
            return Ok(match Self::split_literal_dir(trimmed) {
                (Some(dir), tail) => (dir, tail),
                (None, _) => ("~".to_string(), rest.trim_start_matches(['/', '\\'])),
            });
        }
        let bytes = trimmed.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            if !cfg!(windows) || !matches!(bytes.get(2), Some(b'/' | b'\\')) {
                return Err(GlobError::DriveRooted(branch.to_string()));
            }
            return match Self::split_literal_dir(trimmed) {
                (Some(dir), tail) => Ok((dir, tail)),
                (None, _) => Err(GlobError::DriveRooted(branch.to_string())),
            };
        }
        if trimmed.starts_with('\\') {
            if !cfg!(windows) {
                return Err(GlobError::Rooted(branch.to_string()));
            }
            return Ok(match Self::split_literal_dir(trimmed) {
                (Some(dir), tail) => (dir, tail),
                (None, _) => ("\\".to_string(), trimmed.trim_start_matches('\\')),
            });
        }
        if trimmed.starts_with('/') {
            return Ok(match Self::split_literal_dir(trimmed) {
                (Some(dir), tail) => (dir, tail),
                (None, _) => ("/".to_string(), trimmed.trim_start_matches('/')),
            });
        }
        match Self::split_literal_dir(trimmed) {
            (Some(dir), tail) if dir != "." => Ok((Self::join_path(base, &dir), tail)),
            (_, tail) => Ok((base.to_string(), tail)),
        }
    }

    fn join_path(dir: &str, suffix: &str) -> String {
        if dir == "." {
            suffix.to_string()
        } else if dir.ends_with(['/', '\\']) {
            format!("{dir}{suffix}")
        } else {
            format!("{dir}/{suffix}")
        }
    }

    fn split_literal_dir(pattern: &str) -> (Option<String>, &str) {
        if cfg!(windows) {
            let (dir, tail) = Self::split_raw_dir(pattern);
            return (dir.map(str::to_string), tail);
        }
        let mut atoms = Vec::with_capacity(pattern.len());
        let mut ends = Vec::with_capacity(pattern.len());
        let bytes = pattern.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                atoms.push(GlobAtom::Literal(bytes[i + 1]));
                i += 2;
            } else {
                atoms.push(GlobAtom::Raw(bytes[i]));
                i += 1;
            }
            ends.push(i);
        }
        let prefix = match atoms.iter().copied().position(GlobAtom::is_raw_meta) {
            Some(at) => &atoms[..at],
            None => return (Some(GlobAtom::text(&atoms)), ""),
        };
        let Some(pos) = prefix.iter().rposition(|atom| atom.byte() == b'/') else {
            return (None, pattern);
        };
        let slice = if pos == 0 {
            &prefix[..1]
        } else {
            &prefix[..=pos]
        };
        (Some(GlobAtom::text(slice)), &pattern[ends[pos]..])
    }
}
