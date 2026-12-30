use std::collections::HashSet;

use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;

#[derive(Debug, Clone)]
pub struct Named {
    pub pulls: Vec<(Repo, PrNumber)>,
    pub tickets: Vec<TicketKey>,
}

impl Named {
    pub fn of(text: &str) -> Self {
        let mut pulls = Vec::new();
        let mut seen_pulls = HashSet::new();
        let mut tickets = Vec::new();
        let mut seen_tickets = HashSet::new();
        let mut rest = text;
        while let Some(open) = rest.find('<') {
            let before = &rest[..open];
            Self::scan_plain(
                before,
                &mut pulls,
                &mut seen_pulls,
                &mut tickets,
                &mut seen_tickets,
            );
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find('>') else {
                Self::scan_plain(
                    &rest[open..],
                    &mut pulls,
                    &mut seen_pulls,
                    &mut tickets,
                    &mut seen_tickets,
                );
                rest = "";
                break;
            };
            let inside = &after_open[..close];
            Self::scan_tag(
                inside,
                &mut pulls,
                &mut seen_pulls,
                &mut tickets,
                &mut seen_tickets,
            );
            rest = &after_open[close + 1..];
        }
        if !rest.is_empty() {
            Self::scan_plain(
                rest,
                &mut pulls,
                &mut seen_pulls,
                &mut tickets,
                &mut seen_tickets,
            );
        }
        Self { pulls, tickets }
    }

    pub fn pull_target(repo: &Repo, number: PrNumber) -> String {
        format!("{}/{}#{}", repo.host_or_default(), repo.repo, number)
    }

    fn scan_tag(
        inside: &str,
        pulls: &mut Vec<(Repo, PrNumber)>,
        seen_pulls: &mut HashSet<(String, String, u64)>,
        tickets: &mut Vec<TicketKey>,
        seen_tickets: &mut HashSet<String>,
    ) {
        if inside.starts_with('@') || inside.starts_with('#') || inside.starts_with('!') {
            return;
        }
        let (target, label) = match inside.split_once('|') {
            Some((left, right)) => (left, Some(right)),
            None => (inside, None),
        };
        let target_unescaped = Self::unescape(target);
        if target_unescaped.starts_with("http://") || target_unescaped.starts_with("https://") {
            Self::push_pull(&target_unescaped, pulls, seen_pulls);
        }
        Self::scan_tickets(&target_unescaped, tickets, seen_tickets);
        if let Some(label) = label {
            Self::scan_plain(label, pulls, seen_pulls, tickets, seen_tickets);
        }
    }

    fn scan_plain(
        raw: &str,
        pulls: &mut Vec<(Repo, PrNumber)>,
        seen_pulls: &mut HashSet<(String, String, u64)>,
        tickets: &mut Vec<TicketKey>,
        seen_tickets: &mut HashSet<String>,
    ) {
        let text = Self::unescape(raw);
        Self::scan_bare_urls(&text, pulls, seen_pulls);
        Self::scan_tickets(&text, tickets, seen_tickets);
    }

    fn scan_bare_urls(
        text: &str,
        pulls: &mut Vec<(Repo, PrNumber)>,
        seen_pulls: &mut HashSet<(String, String, u64)>,
    ) {
        let mut cursor = 0;
        while cursor < text.len() {
            let slice = &text[cursor..];
            let next_https = slice.find("https://");
            let next_http = slice.find("http://");
            let offset = match (next_https, next_http) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => break,
            };
            let start = cursor + offset;
            let tail = &text[start..];
            let end = tail
                .find(|ch: char| {
                    ch.is_whitespace() || matches!(ch, '<' | '>' | ')' | ']' | '"' | '\'' | '|')
                })
                .unwrap_or(tail.len());
            let candidate = tail[..end].trim_end_matches(['.', ',', ';', ':']);
            Self::push_pull(candidate, pulls, seen_pulls);
            cursor = start + end.max(1);
        }
    }

    fn push_pull(
        candidate: &str,
        pulls: &mut Vec<(Repo, PrNumber)>,
        seen_pulls: &mut HashSet<(String, String, u64)>,
    ) {
        let Some((repo, number)) = Repo::pull_of(candidate) else {
            return;
        };
        let key = (
            repo.host_or_default().to_string(),
            repo.repo.to_string(),
            number.get(),
        );
        if seen_pulls.insert(key) {
            pulls.push((repo, number));
        }
    }

    fn scan_tickets(text: &str, tickets: &mut Vec<TicketKey>, seen_tickets: &mut HashSet<String>) {
        for token in text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'))
        {
            if token.is_empty() || !token.contains('-') {
                continue;
            }
            if let Ok(key) = token.parse::<TicketKey>() {
                if seen_tickets.insert(key.as_str().to_string()) {
                    tickets.push(key);
                }
            }
        }
    }

    fn unescape(raw: &str) -> String {
        if !raw.contains('&') {
            return raw.to_string();
        }
        raw.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    }
}

#[cfg(test)]
#[path = "tests/named.rs"]
mod tests;
