use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::Cli;
use prw_types::clock;

const TAIL: u64 = 512 * 1024;
const REFUSAL: &str = "PR Watch's guard:";
const SHOWN: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    pub what: String,
    pub result: String,
    pub error: bool,
    pub refused: bool,
    pub at: i64,
}

impl Call {
    fn cut(text: &str) -> String {
        text.chars().take(SHOWN).collect()
    }

    fn from_entries(entries: Vec<LogEntry>, count: usize, since: i64) -> Vec<Call> {
        let mut made: Vec<(String, Call)> = Vec::new();
        for entry in entries {
            let at = entry.at.unwrap_or(0);
            for call in entry.calls {
                let what = format!("{} {}", call.name, call.input);
                made.push((
                    call.id,
                    Call {
                        what: Call::cut(&what),
                        at,
                        ..Call::default()
                    },
                ));
            }
            for result in entry.results {
                if let Some((_, call)) = made.iter_mut().rev().find(|(id, _)| *id == result.call_id)
                {
                    call.error = result.error;
                    call.refused = call.error && result.text.contains(REFUSAL);
                    call.result = Call::cut(&result.text);
                }
            }
        }
        let mut kept: Vec<Call> = made
            .into_iter()
            .map(|(_, call)| call)
            .filter(|call| call.at >= since)
            .collect();
        kept.drain(..kept.len().saturating_sub(count));
        kept
    }

    pub fn calls_in(text: &str, count: usize, since: i64) -> Vec<Call> {
        Self::calls_in_for(Cli::Claude, text, count, since)
    }

    pub fn calls_in_for(cli: Cli, text: &str, count: usize, since: i64) -> Vec<Call> {
        Self::from_entries(SessionLog::parse(cli, text), count, since)
    }

    pub fn calls(path: &Path, count: usize, since: i64) -> Vec<Call> {
        Self::calls_for(Cli::Claude, path, count, since)
    }

    pub fn calls_for(cli: Cli, path: &Path, count: usize, since: i64) -> Vec<Call> {
        Self::from_entries(
            SessionLog::at(cli, path)
                .tail_entries(TAIL)
                .unwrap_or_default(),
            count,
            since,
        )
    }

    pub fn line(&self) -> String {
        let how = match (self.refused, self.error) {
            (true, _) => "refused",
            (false, true) => "error",
            (false, false) => "ok",
        };
        format!(
            "{} {} → {how}: {}",
            clock::local_time(self.at),
            self.what,
            self.result.replace('\n', " ")
        )
    }
}

#[cfg(test)]
#[path = "tests/tail.rs"]
mod tests;
