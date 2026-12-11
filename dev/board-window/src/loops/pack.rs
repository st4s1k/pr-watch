use std::collections::HashSet;

const MAX_SLICE: usize = 120;
const MAX_TOTAL: usize = 400;

#[derive(Clone, Hash, PartialEq, Eq)]
struct SliceRange {
    path: String,
    start: usize,
    end: usize,
}

pub struct PlanPack;

impl PlanPack {
    pub fn pack(plan: &str, read: &mut dyn FnMut(&str) -> String) -> String {
        let mut seen = HashSet::new();
        let mut sections = Vec::new();
        let mut total = 0;
        let mut capped = false;
        for range in Self::ranges(plan) {
            if !seen.insert(range.clone()) {
                continue;
            }
            if total >= MAX_TOTAL {
                capped = true;
                break;
            }
            let text = read(&range.path);
            if text.is_empty() {
                continue;
            }
            let (body, taken, truncated) =
                Self::slice(&text, range.start, range.end, MAX_TOTAL - total);
            if taken == 0 {
                continue;
            }
            total += taken;
            let mut section = format!("### {}:{}-{}\n{body}", range.path, range.start, range.end);
            if truncated {
                section.push_str("\n... (truncated)");
            }
            sections.push(section);
        }
        if sections.is_empty() {
            return String::new();
        }
        let mut out = format!(
            "\n\nPRE-PACKED PLAN SLICES (do not reread these ranges):\n\n{}",
            sections.join("\n\n")
        );
        if capped {
            out.push_str("\n\n... (truncated)");
        }
        out
    }

    fn ranges(plan: &str) -> Vec<SliceRange> {
        let mut out = Vec::new();
        for raw in plan.split_whitespace() {
            let token = raw.trim_matches(|c: char| {
                matches!(
                    c,
                    '`' | '(' | ')' | '[' | ']' | ',' | ';' | ':' | '.' | '\'' | '"'
                )
            });
            if let Some(parsed) = Self::parse_range(token) {
                out.push(parsed);
            }
        }
        out
    }

    fn parse_range(token: &str) -> Option<SliceRange> {
        let (path, range) = token.rsplit_once(':')?;
        let (start_s, end_s) = range.split_once('-')?;
        let start: usize = start_s.parse().ok()?;
        let end: usize = end_s.parse().ok()?;
        if start == 0 || end < start || !Self::valid_path(path) {
            return None;
        }
        Some(SliceRange {
            path: path.to_string(),
            start,
            end,
        })
    }

    fn valid_path(path: &str) -> bool {
        if path.is_empty() || path.starts_with('/') || path.contains('\\') {
            return false;
        }
        if !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'))
        {
            return false;
        }
        path.split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
    }

    fn slice(text: &str, start: usize, end: usize, room: usize) -> (String, usize, bool) {
        let lines: Vec<&str> = text.lines().collect();
        if start > lines.len() {
            return (String::new(), 0, false);
        }
        let want_end = end.min(lines.len());
        let want_len = want_end - start + 1;
        let limit = MAX_SLICE.min(room);
        let take = want_len.min(limit);
        let body = (start..start + take)
            .map(|n| format!("{n}: {}", lines[n - 1]))
            .collect::<Vec<_>>()
            .join("\n");
        (body, take, take < want_len)
    }
}

#[cfg(test)]
#[path = "tests/pack.rs"]
mod tests;
