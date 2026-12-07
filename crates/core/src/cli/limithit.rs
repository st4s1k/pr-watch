use super::logentry::LogEntry;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitHit {
    pub text: String,
    pub at: Option<i64>,
}

pub enum LimitSource<'a> {
    Log(&'a [LogEntry]),
    Screen(&'a [String]),
}

const LAST_LINES: usize = 15;

impl LimitHit {
    pub fn says(text: &str) -> bool {
        let lower = text.to_lowercase();
        ((lower.contains("hit your") || lower.contains("reached your")) && lower.contains("limit"))
            || lower.contains("limit reached")
    }

    pub fn starts(line: &str) -> bool {
        let lower = line.to_lowercase();
        lower.starts_with("you've hit your")
            || lower.starts_with("you've reached your")
            || lower
                .split_once("limit reached")
                .is_some_and(|(before, _)| before.split_whitespace().count() <= 2)
    }

    pub fn screen_tail(lines: &[String]) -> Vec<String> {
        let shown: Vec<&str> = lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        let from = shown.len().saturating_sub(LAST_LINES);
        shown[from..]
            .iter()
            .rev()
            .map(|line| line.trim_start_matches('⎿').trim().replace('’', "'"))
            .collect()
    }

    pub fn on_screen(lines: &[String]) -> Option<String> {
        Self::screen_tail(lines)
            .into_iter()
            .find(|said| Self::starts(said) && Self::says(said))
    }
}
