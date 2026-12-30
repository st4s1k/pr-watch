use serde_json::Value;

use crate::cli::call::Call;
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

    fn collect_targets(input: &Value, is_glob: bool) -> Result<Vec<String>, GlobError> {
        let explicit_path = input["path"]
            .as_str()
            .or(input["file_path"].as_str())
            .filter(|p| !p.is_empty());
        let base = explicit_path.unwrap_or(".");
        let keys: &[&str] = if is_glob {
            &["pattern", "glob"]
        } else {
            &["glob"]
        };
        let mut paths = Vec::new();
        if explicit_path.is_some() || !is_glob {
            paths.push(base.to_string());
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
            for branch in Self::expand_braces(raw)? {
                let target = Self::branch_target(&branch, base)?;
                if !paths.contains(&target) {
                    paths.push(target);
                }
            }
        }
        if paths.is_empty() {
            paths.push(base.to_string());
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

    fn branch_target(branch: &str, base: &str) -> Result<String, GlobError> {
        let trimmed = branch.trim_start_matches('!');
        if trimmed.is_empty() {
            return Ok(base.to_string());
        }
        if trimmed.split(['/', '\\']).any(|seg| seg == "..") {
            return Err(GlobError::ParentTraversal(branch.to_string()));
        }
        if let Some(rest) = trimmed.strip_prefix('~') {
            if !rest.is_empty() && !rest.starts_with(['/', '\\']) {
                return Err(GlobError::UserTilde(branch.to_string()));
            }
            return Ok(Self::literal_dir(trimmed).unwrap_or("~").to_string());
        }
        let bytes = trimmed.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            if !cfg!(windows) || !matches!(bytes.get(2), Some(b'/' | b'\\')) {
                return Err(GlobError::DriveRooted(branch.to_string()));
            }
            return Self::literal_dir(trimmed)
                .map(str::to_string)
                .ok_or_else(|| GlobError::DriveRooted(branch.to_string()));
        }
        if trimmed.starts_with('\\') {
            if !cfg!(windows) {
                return Err(GlobError::Rooted(branch.to_string()));
            }
            return Ok(Self::literal_dir(trimmed).unwrap_or("\\").to_string());
        }
        if trimmed.starts_with('/') {
            return Ok(Self::literal_dir(trimmed).unwrap_or("/").to_string());
        }
        match Self::literal_dir(trimmed) {
            Some(dir) if dir != "." => {
                let target = if base == "." {
                    dir.to_string()
                } else {
                    format!("{}/{dir}", base.trim_end_matches(['/', '\\']))
                };
                Ok(target)
            }
            _ => Ok(base.to_string()),
        }
    }

    fn literal_dir(pattern: &str) -> Option<&str> {
        let prefix = match pattern.find(['*', '?', '[']) {
            Some(at) => &pattern[..at],
            None => return Some(pattern),
        };
        let pos = prefix.rfind(['/', '\\'])?;
        if pos == 0 {
            Some(&prefix[..1])
        } else {
            Some(&prefix[..=pos])
        }
    }
}
