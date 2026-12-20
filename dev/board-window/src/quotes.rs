use crate::decisionswriting::DecisionsWriting;
use std::ops::Range;
use std::path::Path;
use std::process::Command;

const SPEECH_VERBS: [&str; 15] = [
    "said",
    "asked",
    "picked",
    "wrote",
    "replied",
    "answered",
    "told",
    "confirmed",
    "wanted",
    "chose",
    "noted",
    "added",
    "rejected",
    "agreed",
    "words",
];

const INTRODUCERS: [&str; 16] = [
    "decisions",
    "see",
    "item",
    "entry",
    "title",
    "reads",
    "sees",
    "shows",
    "showed",
    "clicks",
    "presses",
    "prints",
    "logs",
    "named",
    "called",
    "marked",
];

const TO_MAINTAINER: [&str; 8] = [
    "told", "ask", "asked", "asking", "show", "shows", "showed", "telling",
];

pub struct Quotes;

impl Quotes {
    pub const EXEMPT_DIRS: [&str; 2] = ["dev/board-window/tests/", "dev/board-window/fixtures/"];
    pub const GUIDANCE: &str = "Write the essence in your own words with the date; exact words belong only in a queue item's Confirmed line, a carried message, or a waiting topic file.";

    pub fn is_exempt(path: &str) -> bool {
        Self::EXEMPT_DIRS.iter().any(|dir| path.starts_with(dir))
    }

    pub fn is_markdown(path: &str) -> bool {
        Path::new(path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
    }

    pub fn hits(text: &str) -> Vec<usize> {
        Self::scan(text, true)
    }

    pub fn staged_hits(root: &Path) -> Vec<(String, usize)> {
        let Ok(diff) = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["diff", "--cached", "-U0", "-M", "--no-color", "--", "*.md"])
            .output()
        else {
            return Vec::new();
        };
        if !diff.status.success() {
            return Vec::new();
        }
        Self::diff_hits(&String::from_utf8_lossy(&diff.stdout))
    }

    pub fn diff_hits(diff: &str) -> Vec<(String, usize)> {
        let mut hits = Vec::new();
        DecisionsWriting::each_file(diff, |path, file_diff| {
            if !Self::is_markdown(path) || Self::is_exempt(path) {
                return;
            }
            DecisionsWriting::each_added_hunk(file_diff, |start_line, hunk| {
                for rel_line in Self::scan(hunk, start_line == 1) {
                    hits.push((path.to_string(), start_line + rel_line - 1));
                }
            });
        });
        hits.dedup();
        hits
    }

    fn scan(text: &str, strip_frontmatter: bool) -> Vec<usize> {
        let lines = Self::mask_blocks(text, strip_frontmatter);
        let mut hits = Vec::new();
        let mut para = String::new();
        let mut para_start = 1usize;

        for (idx, line) in lines.iter().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                Self::scan_paragraph(&para, para_start, &mut hits);
                para.clear();
            } else if trimmed.starts_with('#') {
                Self::scan_paragraph(&para, para_start, &mut hits);
                para.clear();
                Self::scan_paragraph(line, line_no, &mut hits);
            } else {
                if para.is_empty() {
                    para_start = line_no;
                } else {
                    para.push('\n');
                }
                para.push_str(line);
            }
        }
        Self::scan_paragraph(&para, para_start, &mut hits);
        hits.sort_unstable();
        hits.dedup();
        hits
    }

    fn mask_blocks(text: &str, strip_frontmatter: bool) -> Vec<&str> {
        let raw: Vec<&str> = text.lines().collect();
        let mut out = raw.clone();
        let mut start = 0usize;

        if strip_frontmatter && raw.first().is_some_and(|l| l.trim() == "---") {
            if let Some(close) = raw.iter().skip(1).position(|l| l.trim() == "---") {
                let end = close + 1;
                for slot in &mut out[..=end] {
                    *slot = "";
                }
                start = end + 1;
            }
        }

        let mut fence: Option<(char, usize)> = None;
        for slot in &mut out[start..] {
            let trimmed = slot.trim_start();
            if let Some((ch, len)) = fence {
                let run = trimmed.chars().take_while(|&c| c == ch).count();
                if run >= len && trimmed[run..].trim().is_empty() {
                    fence = None;
                }
                *slot = "";
            } else if let Some(ch) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
                let run = trimmed.chars().take_while(|&c| c == ch).count();
                if run >= 3 {
                    fence = Some((ch, run));
                    *slot = "";
                }
            }
        }
        out
    }

    fn scan_paragraph(para: &str, para_start: usize, hits: &mut Vec<usize>) {
        if para.is_empty() || !para.to_ascii_lowercase().contains("maintainer") {
            return;
        }
        let masked = Self::mask_backticks(para);
        let spans = Self::quote_spans(&masked);
        if spans.is_empty() {
            return;
        }

        let mut prev_flagged_end: Option<usize> = None;
        for span in spans {
            let before = &masked[..span.start];
            let quoted = &masked[span.start..span.end];
            let open_len = quoted.chars().next().map_or(0, char::len_utf8);
            let close_len = quoted.chars().next_back().map_or(0, char::len_utf8);
            let inner = &quoted[open_len..quoted.len().saturating_sub(close_len)];
            let after = &masked[span.end..];

            if Self::should_skip(before, inner, after) {
                continue;
            }

            let flagged = Self::preceded_by_maintainer(before)
                || Self::followed_by_maintainer(after)
                || Self::preceded_by_they_or_then(before)
                || Self::is_continuation(&masked, prev_flagged_end, span.start);

            if flagged {
                let line = para_start + before.bytes().filter(|&b| b == b'\n').count();
                hits.push(line);
                prev_flagged_end = Some(span.end);
            }
        }
    }

    fn mask_backticks(para: &str) -> String {
        let mut out = String::with_capacity(para.len());
        let mut in_tick = false;
        for ch in para.chars() {
            if ch == '`' {
                in_tick = !in_tick;
                out.push(' ');
            } else if in_tick && ch != '\n' {
                out.push(' ');
            } else {
                out.push(ch);
            }
        }
        out
    }

    fn quote_spans(text: &str) -> Vec<Range<usize>> {
        let mut spans = Vec::new();
        let mut open: Option<(usize, char)> = None;
        let mut escaped = false;

        for (idx, ch) in text.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            match open {
                None if ch == '"' => open = Some((idx, '"')),
                None if ch == '“' => open = Some((idx, '”')),
                Some((start, close)) if ch == close => {
                    spans.push(start..idx + ch.len_utf8());
                    open = None;
                }
                _ => {}
            }
        }
        spans
    }

    fn should_skip(before: &str, inner: &str, after: &str) -> bool {
        if inner.to_ascii_lowercase().contains("maintainer") {
            return true;
        }
        if before.trim_end().ends_with('(')
            && after.trim_start().starts_with(')')
            && Self::ends_with_paren_date(inner)
        {
            return true;
        }
        if Self::has_introducer(before) {
            return true;
        }
        Self::spoken_to_maintainer(before)
    }

    fn ends_with_paren_date(text: &str) -> bool {
        let trimmed = text.trim_end();
        let Some(without_close) = trimmed.strip_suffix(')') else {
            return false;
        };
        let Some((_, date_part)) = without_close.rsplit_once('(') else {
            return false;
        };
        Self::starts_with_date(date_part.trim()) && date_part.trim().len() == 10
    }

    fn has_introducer(before: &str) -> bool {
        let mut s = before.trim_end();
        s = s.trim_end_matches(|c: char| {
            c.is_ascii_whitespace() || matches!(c, ':' | ',' | '-' | '—' | '–' | '(')
        });
        let lower = s.to_ascii_lowercase();
        let mut trimmed = lower.as_str();
        for article in [" a", " an", " the"] {
            if let Some(rest) = trimmed.strip_suffix(article) {
                trimmed = rest.trim_end();
                break;
            }
        }
        let last = trimmed
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap_or_default();
        INTRODUCERS.contains(&last)
    }

    fn spoken_to_maintainer(before: &str) -> bool {
        let trimmed = before
            .trim_end()
            .trim_end_matches([':', ','])
            .trim_end()
            .to_ascii_lowercase();
        let Some(rest) = trimmed.strip_suffix("maintainer") else {
            return false;
        };
        if rest.chars().next_back().is_some_and(Self::is_word_char) {
            return false;
        }
        let mut lead = rest.trim_end();
        if let Some(without_the) = lead.strip_suffix("the") {
            if without_the
                .chars()
                .next_back()
                .is_none_or(|c| !Self::is_word_char(c))
            {
                lead = without_the.trim_end();
            }
        }
        let last = lead
            .rsplit(|c: char| !Self::is_word_char(c))
            .next()
            .unwrap_or_default();
        TO_MAINTAINER.contains(&last)
    }

    fn preceded_by_maintainer(before: &str) -> bool {
        let Some(after_word) = Self::find_last_maintainer_end(before) else {
            return false;
        };
        Self::matches_lead_and_quote(&before[after_word..])
    }

    fn preceded_by_they_or_then(before: &str) -> bool {
        let they = Self::find_last_word_end(before, "they");
        let then = Self::find_last_word_end(before, "then");
        let pos = match (they, then) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        pos.is_some_and(|at| Self::matches_lead_and_quote(&before[at..]))
    }

    fn followed_by_maintainer(after: &str) -> bool {
        let trimmed = after.trim_start();
        let Some(first) = trimmed.chars().next() else {
            return false;
        };
        if !matches!(first, '(' | '—' | '–' | '-' | ',') {
            return false;
        }
        let mut limit = trimmed.len().min(80);
        while !trimmed.is_char_boundary(limit) {
            limit -= 1;
        }
        let window = &trimmed[..limit];
        let cut = window.find(['.', '!', '?']).unwrap_or(window.len());
        let window = &window[..cut];
        let window = if first == '(' {
            window.find(')').map_or(window, |end| &window[..end])
        } else {
            window
        };
        Self::find_last_maintainer_end(window).is_some()
    }

    fn is_continuation(masked: &str, prev_flagged_end: Option<usize>, span_start: usize) -> bool {
        let Some(prev_end) = prev_flagged_end else {
            return false;
        };
        let gap = &masked[prev_end..span_start];
        if Self::has_sentence_break(gap) {
            return false;
        }
        let norm = gap.trim().to_ascii_lowercase();
        matches!(
            norm.as_str(),
            "," | ";" | "and" | ", and" | "; and" | ", then" | "and then" | "or" | ", or"
        )
    }

    fn matches_lead_and_quote(between: &str) -> bool {
        if Self::has_sentence_break(between) {
            return false;
        }
        let trimmed = between.trim_end();
        if let Some(before_colon) = trimmed.strip_suffix(':') {
            let lead = before_colon.trim();
            if lead.chars().all(|c| {
                c.is_ascii_whitespace()
                    || c.is_ascii_digit()
                    || matches!(c, ',' | '(' | ')' | '-' | ':' | '/' | '–' | '—')
            }) {
                return true;
            }
            let after_comma =
                lead.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
            if Self::starts_with_date(after_comma) {
                return true;
            }
            return Self::ends_with_speech_clause(lead);
        }
        Self::ends_with_speech_clause(trimmed)
    }

    fn ends_with_speech_clause(raw: &str) -> bool {
        let mut s = raw
            .trim_end()
            .trim_end_matches([',', ':'])
            .trim_end()
            .to_ascii_lowercase();
        loop {
            let next = Self::strip_trailing_modifier(&s);
            if next.len() == s.len() {
                break;
            }
            s = next;
        }
        let s = s.trim_end();
        let last = s
            .rsplit(|c: char| !Self::is_word_char(c))
            .next()
            .unwrap_or_default();
        if !SPEECH_VERBS.contains(&last) {
            return false;
        }
        let prefix = s[..s.len() - last.len()].trim();
        Self::prefix_word_count(prefix) <= 2
    }

    fn strip_trailing_modifier(s: &str) -> String {
        let t = s.trim_end();
        if let Some(before_paren) = t.strip_suffix(')') {
            if let Some((head, inside)) = before_paren.rsplit_once('(') {
                if Self::is_date_or_time(inside.trim()) {
                    return head.trim_end().to_string();
                }
            }
        }
        for tail in [" that", " with", " for", " to", " me", " us", " on", " in"] {
            if let Some(head) = t.strip_suffix(tail) {
                return head.trim_end().to_string();
            }
        }
        let last_token = t
            .rsplit(|c: char| c.is_ascii_whitespace() || c == ',')
            .next()
            .unwrap_or_default();
        if !last_token.is_empty() && Self::is_date_or_time(last_token) {
            return t[..t.len() - last_token.len()]
                .trim_end_matches(|c: char| c.is_ascii_whitespace() || c == ',')
                .to_string();
        }
        t.to_string()
    }

    fn prefix_word_count(prefix: &str) -> usize {
        let mut count = 0usize;
        let mut in_paren = 0usize;
        let mut in_word = false;
        let mut current = String::new();
        for ch in prefix.chars() {
            if ch == '(' {
                in_paren += 1;
                in_word = false;
                current.clear();
                continue;
            }
            if ch == ')' {
                in_paren = in_paren.saturating_sub(1);
                in_word = false;
                current.clear();
                continue;
            }
            if in_paren > 0 {
                continue;
            }
            if Self::is_word_char(ch) {
                if !in_word {
                    in_word = true;
                }
                current.push(ch);
            } else if in_word {
                if !Self::is_date_or_time(&current) {
                    count += 1;
                }
                current.clear();
                in_word = false;
            }
        }
        if in_word && !Self::is_date_or_time(&current) {
            count += 1;
        }
        count
    }

    fn is_date_or_time(s: &str) -> bool {
        Self::starts_with_date(s)
            || s.chars()
                .all(|c| c.is_ascii_digit() || matches!(c, ':' | '-' | '/' | ',' | ' '))
    }

    fn starts_with_date(s: &str) -> bool {
        let b = s.as_bytes();
        b.len() >= 10
            && b[0..4].iter().all(u8::is_ascii_digit)
            && b[4] == b'-'
            && b[5..7].iter().all(u8::is_ascii_digit)
            && b[7] == b'-'
            && b[8..10].iter().all(u8::is_ascii_digit)
    }

    fn has_sentence_break(s: &str) -> bool {
        let mut depth = 0usize;
        let mut chars = s.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                '!' | '?' if depth == 0 => return true,
                '.' if depth == 0 && chars.peek().is_none_or(|n| n.is_whitespace()) => return true,
                _ => {}
            }
        }
        false
    }

    fn find_last_maintainer_end(text: &str) -> Option<usize> {
        let lower = text.to_ascii_lowercase();
        let needle = "maintainer";
        let mut end = lower.len();
        while let Some(pos) = lower[..end].rfind(needle) {
            let before_ok = pos == 0
                || !lower[..pos]
                    .chars()
                    .next_back()
                    .is_some_and(Self::is_word_char);
            let after_pos = pos + needle.len();
            let after = &text[after_pos..];
            let possess_len = if after.starts_with("'s") || after.starts_with("’s") {
                after.char_indices().nth(2).map_or(after.len(), |(i, _)| i)
            } else {
                0
            };
            let check_from = after_pos + possess_len;
            let after_ok = check_from == text.len()
                || !text[check_from..]
                    .chars()
                    .next()
                    .is_some_and(Self::is_word_char);
            if before_ok && after_ok {
                return Some(check_from);
            }
            end = pos;
        }
        None
    }

    fn find_last_word_end(text: &str, word: &str) -> Option<usize> {
        let lower = text.to_ascii_lowercase();
        let mut end = lower.len();
        while let Some(pos) = lower[..end].rfind(word) {
            let before_ok = pos == 0
                || !lower[..pos]
                    .chars()
                    .next_back()
                    .is_some_and(Self::is_word_char);
            let after_pos = pos + word.len();
            let after_ok = after_pos == lower.len()
                || !lower[after_pos..]
                    .chars()
                    .next()
                    .is_some_and(Self::is_word_char);
            if before_ok && after_ok {
                return Some(after_pos);
            }
            end = pos;
        }
        None
    }

    fn is_word_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '_'
    }
}
