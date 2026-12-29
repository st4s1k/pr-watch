use std::path::PathBuf;

use crate::atomicfile::{AtomicFile, LockScope};
use prw_guard::StepKind;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

pub struct Seen<'a> {
    pub state_dir: &'a StateDir,
}

pub struct Piece {
    pub id: Value,
    pub bytes: Vec<u8>,
}

impl Seen<'_> {
    fn file(&self) -> PathBuf {
        self.state_dir.join("instructions").join("seen.json")
    }

    fn kept(&self) -> Value {
        std::fs::read_to_string(self.file())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}))
    }

    pub(crate) fn hash(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let digest = Sha256::digest(bytes);
        let mut out = String::with_capacity(digest.len() * 2);
        for byte in digest {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
        out
    }

    pub fn changed(&self, step: StepKind, id: &Value, bytes: &[u8]) -> bool {
        self.kept()[step.key()][id.to_string()]
            .as_str()
            .is_some_and(|saved| saved != Self::hash(bytes))
    }

    pub fn record(&self, step: StepKind, pieces: &[Piece]) -> std::io::Result<()> {
        AtomicFile::lock_and_run(
            self.state_dir,
            LockScope::Seen,
            |why| why,
            || {
                let mut kept = self.kept();
                let mut hashes: Map<String, Value> =
                    kept[step.key()].as_object().cloned().unwrap_or_default();
                hashes.extend(
                    pieces
                        .iter()
                        .map(|piece| (piece.id.to_string(), json!(Self::hash(&piece.bytes)))),
                );
                kept[step.key()] = Value::Object(hashes);
                self.save(&kept)
            },
        )
    }

    pub fn forget(&self, id: &Value) -> std::io::Result<()> {
        AtomicFile::lock_and_run(
            self.state_dir,
            LockScope::Seen,
            |why| why,
            || {
                let mut kept = self.kept();
                let key = id.to_string();
                let dropped = kept
                    .as_object_mut()
                    .into_iter()
                    .flat_map(|steps| steps.values_mut())
                    .filter_map(Value::as_object_mut)
                    .filter_map(|hashes| hashes.remove(&key))
                    .count();
                if dropped == 0 {
                    return Ok(());
                }
                self.save(&kept)
            },
        )
    }

    fn save(&self, kept: &Value) -> std::io::Result<()> {
        let file = self.file();
        AtomicFile::write(&file, format!("{kept:#}\n").as_bytes())
    }
}

#[cfg(test)]
#[path = "tests/seen.rs"]
mod tests;
