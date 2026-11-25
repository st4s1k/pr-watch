//! The reader's small pieces: ticket keys, Markdown to plain words, paths, branch names, hashes. Pure.
use std::path::Path;

use sha2::{Digest, Sha256};

pub const STEPS: [&str; 6] = ["Branch", "Code", "Tests", "Verify", "Hand over", "Merged"];
pub const CLOSED: [&str; 6] = [
    "closed",
    "done",
    "won't do",
    "resolved",
    "cancelled",
    "canceled",
];

/// The reader's pieces as functions of text; no state.
pub struct Words;

impl Words {
    pub(crate) fn is_word(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '_'
    }

    /// Whether `needle` stands in `text` with no word character just before it (`\bneedle`), and, when `whole`, none just
    /// after it either (`\bneedle\b`). Case counts: the caller lowercases.
    pub fn has_word(text: &str, needle: &str, whole: bool) -> bool {
        text.match_indices(needle).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + needle.len()..].chars().next();
            !before.is_some_and(Self::is_word) && (!whole || !after.is_some_and(Self::is_word))
        })
    }

    /// The length of the ticket name that starts at `at` (ABC-12: 6), none when none starts there: an upper-case letter,
    /// at least `more` letters or digits, a dash, digits. Its end is not checked.
    fn ticket_len(chars: &[char], at: usize, more: usize) -> Option<usize> {
        if !chars.get(at)?.is_ascii_uppercase() {
            return None;
        }
        let mut i = at + 1;
        while chars
            .get(i)
            .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            i += 1;
        }
        if i - at - 1 < more || chars.get(i) != Some(&'-') {
            return None;
        }
        let mut end = i + 1;
        while chars.get(end).is_some_and(char::is_ascii_digit) {
            end += 1;
        }
        (end > i + 1).then_some(end - at)
    }

    /// The length of the key (ABC-12) that starts at `at`, none when none does. Its end is not checked.
    pub(crate) fn key_len(chars: &[char], at: usize) -> Option<usize> {
        Self::ticket_len(chars, at, 1)
    }

    /// The length of a code (INV-7, or X-1: one letter is enough) that starts at `at`, none when none does.
    pub(crate) fn code_len(chars: &[char], at: usize) -> Option<usize> {
        Self::ticket_len(chars, at, 0)
    }

    /// Where each key of `chars` starts, and its length: a whole key, not xABC-12 and not ABC-12x.
    fn spans(chars: &[char]) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let starts = i == 0 || !Self::is_word(chars[i - 1]);
            match Self::key_len(chars, i)
                .filter(|len| starts && !chars.get(i + len).is_some_and(|c| Self::is_word(*c)))
            {
                Some(len) => {
                    found.push((i, len));
                    i += len;
                }
                None => i += 1,
            }
        }
        found
    }

    /// Every key in `s`, in order.
    pub fn keys_in(s: &str) -> Vec<String> {
        let chars: Vec<char> = s.chars().collect();
        Self::spans(&chars)
            .iter()
            .map(|(at, len)| chars[*at..at + len].iter().collect())
            .collect()
    }

    /// The first key in `s` and the number of characters before it.
    pub fn first_key(s: &str) -> Option<(usize, String)> {
        let chars: Vec<char> = s.chars().collect();
        Self::spans(&chars)
            .first()
            .map(|(at, len)| (*at, chars[*at..at + len].iter().collect()))
    }

    /// Whether `s` is one key and nothing else.
    pub fn is_key(s: &str) -> bool {
        let chars: Vec<char> = s.chars().collect();
        Self::key_len(&chars, 0) == Some(chars.len())
    }

    /// Where `key` stands in `branch` as a part of its own: after the start or a "/", before a "-" or the end.
    fn key_at(branch: &str, key: &str) -> Option<usize> {
        branch.match_indices(key).map(|(at, _)| at).find(|at| {
            let after = &branch[at + key.len()..];
            (*at == 0 || branch[..*at].ends_with('/'))
                && (after.is_empty() || after.starts_with('-'))
        })
    }

    /// The key a branch carries, of `keys`: feature/KEY, feature/KEY-<suffix>, fix/KEY, KEY-<suffix>; "" for none.
    pub fn key_of(branch: &str, keys: &[String]) -> String {
        keys.iter()
            .find(|key| Self::key_at(branch, key).is_some())
            .cloned()
            .unwrap_or_default()
    }

    /// Whether `text` names `key` as a whole key: "[ABC-12] Fix", "feature/ABC-12-retry"; not ABC-123, not XABC-12.
    pub fn names_key(text: &str, key: &str) -> bool {
        let (text, key) = (text.to_ascii_lowercase(), key.to_ascii_lowercase());
        text.match_indices(&key).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + key.len()..].chars().next();
            !before.is_some_and(|c| c.is_ascii_alphanumeric())
                && !after.is_some_and(|c| c.is_ascii_digit())
        })
    }

    /// feature/KEY-<suffix> becomes feature/KEY.
    pub fn branch_stem(branch: &str, key: &str) -> String {
        Self::key_at(branch, key)
            .map_or(branch, |at| &branch[..at + key.len()])
            .to_string()
    }

    /// The name at `at` in a Where cell: an optional backtick, the name, an optional backtick; and where it ends.
    fn name_at(chars: &[char], at: usize) -> Option<(String, usize)> {
        let start = at + usize::from(chars.get(at) == Some(&'`'));
        let end = (start..chars.len())
            .find(|i| !(Self::is_word(chars[*i]) || chars[*i] == '.' || chars[*i] == '-'))
            .unwrap_or(chars.len());
        (end > start).then(|| {
            (
                chars[start..end].iter().collect(),
                end + usize::from(chars.get(end) == Some(&'`')),
            )
        })
    }

    /// The repos a subtask's Where cell names, home first: the names at its start, separated by commas ("pricing,
    /// platform"). The first name not followed by a comma ends the list ("platform #353, merged" is platform).
    pub fn where_repos(cell: &str) -> Vec<String> {
        let chars: Vec<char> = cell.chars().collect();
        let skip = |from: usize| {
            (from..chars.len())
                .find(|i| !chars[*i].is_whitespace())
                .unwrap_or(chars.len())
        };
        let Some((first, mut end)) = Self::name_at(&chars, skip(0)) else {
            return Vec::new();
        };
        let mut found = vec![first];
        while chars.get(skip(end)) == Some(&',') {
            let Some((name, next)) = Self::name_at(&chars, skip(skip(end) + 1)) else {
                break;
            };
            found.push(name);
            end = next;
        }
        found
    }

    /// The part of a repo's name that tells it from the folders beside it, for the session's name: acme-svc-billing
    /// beside acme-orders is "billing"; the whole name when no neighbour shares its start.
    pub fn repo_part(name: &str, neighbours: &[impl AsRef<str>]) -> String {
        let a: Vec<&str> = name.split('-').collect();
        let mut cut = 0;
        for beside in neighbours.iter().map(AsRef::as_ref).filter(|n| *n != name) {
            let b: Vec<&str> = beside.split('-').collect();
            let mut i = 0;
            while i < (a.len() - 1).min(b.len()) && a[i] == b[i] {
                i += 1;
            }
            cut = cut.max(i);
        }
        a[cut..].join("-")
    }

    /// A repo's short name beside this one: what its name adds to the part both share (acme-platform beside
    /// acme-svc-billing: platform).
    pub fn repo_alias(service: &str, name: &str) -> String {
        let a: Vec<&str> = service.split('-').collect();
        let b: Vec<&str> = name.split('-').collect();
        let mut i = 0;
        while i + 1 < a.len().min(b.len()) && a[i] == b[i] {
            i += 1;
        }
        let rest = b[i..].join("-");
        if rest.is_empty() {
            name.to_string()
        } else {
            rest
        }
    }

    /// Markdown to plain text for a terminal line: no backticks or bold, one space between words.
    pub fn plain(s: &str) -> String {
        s.replace("**", "")
            .replace('`', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The text up to its first "; " or ". ". Not at an arrow: "0.1.58 → 0.1.60" is one fact.
    pub fn first_clause(s: &str) -> String {
        let text = Self::plain(s);
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let end = chars
            .windows(2)
            .find(|w| matches!(w[0].1, ';' | '.') && w[1].1.is_whitespace());
        text[..end.map_or(text.len(), |w| w[0].0)].to_string()
    }

    /// `s` without any of `chars` at either end.
    pub fn trim_chars(s: &str, chars: &str) -> String {
        s.trim_matches(|c| chars.contains(c)).to_string()
    }

    /// The number of a key: ABC-12 is 12.
    pub fn short(key: &str) -> String {
        key.rsplit('-')
            .next()
            .filter(|last| !last.is_empty())
            .unwrap_or(key)
            .to_string()
    }

    pub fn hash(text: &str) -> String {
        let sum = Sha256::digest(text.as_bytes());
        sum.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// A path's last name, "" for none.
    pub fn basename(path: &Path) -> String {
        path.file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
