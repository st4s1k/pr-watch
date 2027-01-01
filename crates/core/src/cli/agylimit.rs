use super::limithit::LimitHit;

pub(super) struct AgyLimit;

impl AgyLimit {
    pub(super) fn limit_text(text: &str) -> bool {
        let lower = text.to_lowercase();
        lower.contains("quota")
            || lower.contains("rate limit")
            || lower.contains("rate_limit")
            || lower.contains("resource_exhausted")
            || lower.contains("too many requests")
            || Self::has_http_429(&lower)
    }

    pub(super) fn on_screen(lines: &[String]) -> Option<String> {
        LimitHit::on_screen(lines).or_else(|| {
            LimitHit::screen_tail(lines)
                .into_iter()
                .find(|said| Self::screen_limit_line(said))
        })
    }

    fn has_http_429(lower: &str) -> bool {
        let trimmed = lower.trim_start();
        let error_prefixed = trimmed.starts_with("error:") || trimmed.starts_with("api error");
        lower.match_indices("429").any(|(idx, _)| {
            let before = &lower[..idx];
            let after = &lower[idx + 3..];
            let left_ok = before
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && !matches!(c, '#' | ':' | '_' | '-'));
            let right_ok = after
                .chars()
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
            if !left_ok || !right_ok {
                return false;
            }
            let prev_word = before
                .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '=' | '(' | '['))
                .rsplit(|c: char| c.is_whitespace() || matches!(c, ':' | '=' | '(' | '['))
                .next()
                .unwrap_or_default();
            let after_trimmed = after.trim_start_matches(|c: char| {
                c.is_whitespace() || matches!(c, ':' | '-' | ')' | ']')
            });
            error_prefixed
                || matches!(prev_word, "http" | "status" | "code" | "error")
                || prev_word.starts_with("http/")
                || ["too many", "resource_exhausted", "rate", "quota", "limit"]
                    .iter()
                    .any(|word| after_trimmed.starts_with(word))
        })
    }

    fn is_tui_chrome(line: &str) -> bool {
        line.starts_with("...")
            || line.chars().next().is_some_and(|c| {
                matches!(
                    c,
                    '●' | '○' | '•' | '⏺' | '…' | '└' | '├' | '│' | '>' | '❯' | '\u{2800}'
                        ..='\u{28FF}'
                )
            })
    }

    fn screen_limit_line(line: &str) -> bool {
        if Self::is_tui_chrome(line) {
            return false;
        }
        let lower = line.to_lowercase();
        let banner = [
            "error:",
            "api error",
            "resource_exhausted",
            "429 too many requests",
            "quota exceeded",
            "rate limit",
            "rate_limit",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix));
        if banner {
            return Self::limit_text(&lower);
        }
        Self::has_http_429(&lower)
            || lower.contains("resource_exhausted")
            || lower.contains("too many requests")
            || lower.contains("quota exceeded")
    }
}
