//! The Jira key a PR names: in its branch, then its title, then its description (bin/cards/ticketkey.py is the reference). A key is
//! `ABC-123` on its own; in a branch the lower-case `abc-123` at the start of a part counts too. Ids of other things
//! (CVE-2026-1, SHA-256) are no tickets.
const NOT_TICKETS: [&str; 26] = [
    "AES", "CVE", "GH", "GHSA", "GO", "HTTP", "ISO", "JDK", "JEP", "PR", "PYSEC", "RFC", "RHSA",
    "RSA", "SHA", "SSL", "TLS", "UTF", "BUGFIX", "CHORE", "FEAT", "FEATURE", "FIX", "HOTFIX",
    "JAVA", "NODE",
];

/// The key of the first place that names one: the branch, then the title, then the description.
pub fn find(branch: &str, title: &str, body: &str) -> Option<String> {
    keys(branch, true)
        .into_iter()
        .next()
        .or_else(|| keys(title, false).into_iter().next())
        .or_else(|| keys(body, false).into_iter().next())
}

fn keys(text: &str, branch: bool) -> Vec<String> {
    let bytes = text.as_bytes();
    let alnum = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_alphanumeric);
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let starts = !at.checked_sub(1).is_some_and(alnum);
        let part_start = at == 0 || bytes[at - 1] == b'/';
        let upper = bytes[at].is_ascii_uppercase();
        let lower = branch && part_start && bytes[at].is_ascii_lowercase();
        if starts && (upper || lower) {
            if let Some(end) = key_end(bytes, at, upper) {
                let key = text[at..end].to_ascii_uppercase();
                let after = bytes.get(end).copied();
                let closes = if upper {
                    !alnum(end)
                } else {
                    after.is_none_or(|c| b"-_/.".contains(&c))
                };
                if closes
                    && key
                        .split('-')
                        .next()
                        .is_some_and(|project| !NOT_TICKETS.contains(&project))
                {
                    found.push(key);
                }
                at = end;
                continue;
            }
        }
        at += 1;
    }
    found
}

/// Where a key that starts at `from` ends: letters, digits and `_`, a `-`, digits.
fn key_end(bytes: &[u8], from: usize, upper: bool) -> Option<usize> {
    let word = |c: &u8| {
        c.is_ascii_digit()
            || c == &b'_'
            || if upper {
                c.is_ascii_uppercase()
            } else {
                c.is_ascii_lowercase()
            }
    };
    let mut at = from + 1;
    while bytes.get(at).is_some_and(word) {
        at += 1;
    }
    if at == from + 1 || bytes.get(at) != Some(&b'-') {
        return None;
    }
    let digits = at + 1;
    let mut end = digits;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    (end > digits).then_some(end)
}
