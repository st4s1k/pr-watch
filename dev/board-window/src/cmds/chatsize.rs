use num_traits::ToPrimitive;
use prw_core::cli::log::SessionLog;
use prw_core::cli::Cli;
use serde_json::Value;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const PIECE: u64 = 64 * 1024;

pub struct ChatSize;

impl ChatSize {
    pub fn tokens(cli: Cli, path: &Path) -> Option<u64> {
        Self::newest(cli, &mut File::open(path).ok()?).filter(|tokens| *tokens > 0)
    }

    fn newest(cli: Cli, log: &mut (impl Read + Seek)) -> Option<u64> {
        let mut start = log.seek(SeekFrom::End(0)).ok()?;
        let mut tail: Vec<Vec<u8>> = Vec::new();
        while start > 0 {
            let size = start.min(PIECE);
            start -= size;
            log.seek(SeekFrom::Start(start)).ok()?;
            let mut piece = Vec::new();
            log.by_ref().take(size).read_to_end(&mut piece).ok()?;
            while let Some(cut) = piece.iter().rposition(|byte| *byte == b'\n') {
                tail.push(piece.split_off(cut + 1));
                piece.truncate(cut);
                if let Some(tokens) = Self::of_line(cli, &Self::joined(&mut tail)) {
                    return Some(tokens);
                }
            }
            tail.push(piece);
        }
        Self::of_line(cli, &Self::joined(&mut tail))
    }

    fn joined(tail: &mut Vec<Vec<u8>>) -> String {
        let bytes: Vec<u8> = tail.drain(..).rev().flatten().collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn of_line(cli: Cli, line: &str) -> Option<u64> {
        if line.contains("\"compact_boundary\"") {
            if let Some(tokens) = Self::after_compaction(line) {
                return Some(tokens);
            }
        }
        if !line.contains("_tokens\"") {
            return None;
        }
        let entry = SessionLog::parse(cli, line).pop()?;
        let used = entry.tokens.filter(|_| !entry.sidechain)?;
        (used.input + used.cache_creation + used.cache_read + used.output)
            .to_u64()
            .filter(|tokens| *tokens > 0)
    }

    fn after_compaction(line: &str) -> Option<u64> {
        let entry: Value = serde_json::from_str(line).ok()?;
        (entry["type"] == "system" && entry["subtype"] == "compact_boundary")
            .then(|| entry["compactMetadata"]["postTokens"].as_u64().unwrap_or(0))
    }
}

#[cfg(test)]
#[path = "tests/chatsize.rs"]
mod tests;
