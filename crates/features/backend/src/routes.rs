use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{json, Value};

use crate::runtime::AppRuntime;

pub struct Backend;

impl Backend {
    pub fn split_path(path: &str) -> (&str, HashMap<String, String>) {
        match path.split_once('?') {
            Some((route, query)) => (route, Self::parse_query(query)),
            None => (path, HashMap::new()),
        }
    }

    fn parse_query(query: &str) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_k, raw_v) = pair.split_once('=').unwrap_or((pair, ""));
            out.insert(Self::decode(raw_k), Self::decode(raw_v));
        }
        out
    }

    fn decode(raw: &str) -> String {
        let bytes = raw.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'+' => {
                    out.push(b' ');
                    i += 1;
                }
                b'%' if i + 2 < bytes.len() => {
                    let hi = (bytes[i + 1] as char).to_digit(16);
                    let lo = (bytes[i + 2] as char).to_digit(16);
                    if let (Some(h), Some(l)) = (hi, lo) {
                        if let Ok(byte) = u8::try_from(h * 16 + l) {
                            out.push(byte);
                            i += 3;
                            continue;
                        }
                    }
                    out.push(b'%');
                    i += 1;
                }
                byte => {
                    out.push(byte);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    pub fn get(runtime: &AppRuntime, path: &str) -> (u16, Value) {
        crate::readpath::ReadPath::get_live(runtime, path)
    }

    pub fn post(runtime: &Arc<AppRuntime>, path: &str, body: &Value) -> (u16, Value) {
        let _ = (runtime, path, body);
        Self::not_yet()
    }

    pub(crate) fn has_post(_route: &str) -> bool {
        false
    }

    pub fn not_yet() -> (u16, Value) {
        (
            404,
            json!({"error": "not found", "message": "This address is not built into this app yet."}),
        )
    }
}
