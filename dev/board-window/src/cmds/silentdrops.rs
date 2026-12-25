use super::refactorfind::{Kind, Measure};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const TOP: usize = 3;

pub const LINT_TABLES: [&str; 4] = [
    "Cargo.toml",
    "dev/board-window/Cargo.toml",
    "dev/ticketboard/crates/ticketboard/Cargo.toml",
    "dev/cargo-slot/Cargo.toml",
];

const DEV_ROOTS: [(&str, &str); 3] = [
    ("dev/board-window/src", "prw-dev"),
    ("dev/ticketboard/crates/ticketboard/src", "ticketboard"),
    ("dev/cargo-slot/src", "cargo-slot"),
];

pub struct SilentDropScan {
    pub measures: Vec<Measure>,
    pub let_underscores: u64,
}

#[derive(Default)]
struct Counts {
    let_underscores: u64,
    bare_oks: u64,
}

pub struct SilentDrops;

impl SilentDrops {
    pub fn scan(repo: &Path) -> SilentDropScan {
        let mut per_crate: BTreeMap<String, u64> = BTreeMap::new();
        let mut let_underscores = 0u64;

        let mut app_files = Vec::new();
        collect_rs(&repo.join("crates"), &mut app_files);
        for path in app_files {
            let Ok(rel) = path.strip_prefix(repo) else {
                continue;
            };
            let rel_str = rel.to_string_lossy();
            if !is_non_test_src(&rel_str) {
                continue;
            }
            let Some(crate_name) = rel_str
                .split_once("/src/")
                .and_then(|(head, _)| head.rsplit('/').next())
            else {
                continue;
            };
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let counts = count_in(&text);
            let_underscores += counts.let_underscores;
            let total = counts.let_underscores + counts.bare_oks;
            if total > 0 {
                *per_crate.entry(crate_name.to_string()).or_default() += total;
            }
        }

        for (rel_root, crate_name) in DEV_ROOTS {
            let mut files = Vec::new();
            collect_rs(&repo.join(rel_root), &mut files);
            for path in files {
                let Ok(rel) = path.strip_prefix(repo) else {
                    continue;
                };
                let rel_str = rel.to_string_lossy();
                if !is_non_test_src(&rel_str) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&path) else {
                    continue;
                };
                let counts = count_in(&text);
                let_underscores += counts.let_underscores;
                let total = counts.let_underscores + counts.bare_oks;
                if total > 0 {
                    *per_crate.entry(crate_name.to_string()).or_default() += total;
                }
            }
        }

        let mut measures: Vec<Measure> = per_crate
            .into_iter()
            .map(|(what, number)| Measure {
                kind: Kind::SilentDrop,
                what,
                number,
            })
            .collect();
        measures.sort_by(|a, b| {
            Reverse(a.number)
                .cmp(&Reverse(b.number))
                .then_with(|| a.what.cmp(&b.what))
        });
        measures.truncate(TOP);

        SilentDropScan {
            measures,
            let_underscores,
        }
    }

    pub fn lint_enabled(repo: &Path) -> bool {
        LINT_TABLES.iter().all(|rel| {
            fs::read_to_string(repo.join(rel))
                .is_ok_and(|text| text.contains("let_underscore_must_use"))
        })
    }

    pub fn enable_item(at: &str) -> (String, String, String) {
        let title = "Enable clippy let_underscore_must_use in all four lint tables.".to_string();
        let text = format!(
            "**{title}** *(S · refactor)* Found by the finder pass ({at}): non-test `src/` has 0 `let _ =` drops left across all 4 workspaces. \
             Add `let_underscore_must_use = \"warn\"` to `Cargo.toml`, `dev/board-window/Cargo.toml`, `dev/ticketboard/crates/ticketboard/Cargo.toml`, and `dev/cargo-slot/Cargo.toml`. \
             It changes no behaviour: the tests pass unchanged.\n\
             Gain: 4 lint tables enforce let_underscore_must_use\n\
             Follows: DECISIONS \"New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).\"\n"
        );
        (
            "refactor-find-enable-let-underscore-must-use".to_string(),
            title,
            text,
        )
    }
}

fn is_non_test_src(rel: &str) -> bool {
    rel.contains("/src/")
        && !rel
            .split('/')
            .any(|part| part == "tests" || part == "tests.rs")
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| name == "target" || name == "tests")
            {
                continue;
            }
            collect_rs(&path, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
        {
            out.push(path);
        }
    }
}

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn literal_end(c: &[u8], i: usize) -> Option<usize> {
    let n = c.len();
    let find = |from: usize, stop: &dyn Fn(usize) -> bool| (from..n).find(|k| stop(*k));
    match c[i] {
        b'/' if c.get(i + 1) == Some(&b'/') => Some(find(i, &|k| c[k] == b'\n').unwrap_or(n)),
        b'/' if c.get(i + 1) == Some(&b'*') => {
            Some(find(i + 2, &|k| c[k] == b'*' && c.get(k + 1) == Some(&b'/')).map_or(n, |k| k + 2))
        }
        b'r' if i == 0 || !is_ident(c[i - 1]) || c[i - 1] == b'b' => {
            let hashes = c[i + 1..].iter().take_while(|byte| **byte == b'#').count();
            if c.get(i + 1 + hashes) != Some(&b'"') {
                return None;
            }
            let close = |k: usize| {
                c[k] == b'"' && c[k + 1..].iter().take_while(|b| **b == b'#').count() >= hashes
            };
            Some(find(i + 2 + hashes, &close).map_or(n, |k| k + 1 + hashes))
        }
        b'"' => {
            let mut j = i + 1;
            while j < n && c[j] != b'"' {
                j += if c[j] == b'\\' { 2 } else { 1 };
            }
            Some((j + 1).min(n))
        }
        b'\'' if c.get(i + 1) == Some(&b'\\') => {
            Some(find(i + 3, &|k| c[k] == b'\'').map_or(n, |k| k + 1))
        }
        b'\'' if c.get(i + 1).is_some_and(|b| *b >= 0x80) => {
            Some(find(i + 2, &|k| c[k] == b'\'').map_or(n, |k| k + 1))
        }
        b'\'' if c.get(i + 2) == Some(&b'\'') => Some(i + 3),
        _ => None,
    }
}

fn blank_literals(text: &str) -> String {
    let source = text.as_bytes();
    let mut bytes = source.to_vec();
    let mut i = 0;
    while i < source.len() {
        match literal_end(source, i) {
            Some(end) => {
                for byte in &mut bytes[i..end] {
                    if *byte != b'\n' {
                        *byte = b' ';
                    }
                }
                i = end.max(i + 1);
            }
            None => i += 1,
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

fn is_bound_or_returned(stmt: &str) -> bool {
    if stmt.starts_with("let ")
        || stmt.starts_with("return ")
        || stmt.starts_with("return\t")
        || stmt.starts_with("return\n")
    {
        return true;
    }
    let (mut paren, mut bracket, mut brace) = (0usize, 0usize, 0usize);
    for byte in stmt.bytes() {
        match byte {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'{' => brace += 1,
            b'}' => brace = brace.saturating_sub(1),
            b'=' | b'|' if paren == 0 && bracket == 0 && brace == 0 => return true,
            _ => {}
        }
    }
    false
}

fn cfg_test_item_end(b: &[u8], start: usize) -> usize {
    let (mut paren, mut bracket, mut brace) = (0usize, 0usize, 0usize);
    let mut i = start;
    while i < b.len() {
        match b[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'{' => brace += 1,
            b'}' => {
                brace = brace.saturating_sub(1);
                if paren == 0 && bracket == 0 && brace == 0 {
                    return i + 1;
                }
            }
            b';' if paren == 0 && bracket == 0 && brace == 0 => return i + 1,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

fn blank_cfg_test(blanked: &str) -> String {
    const ATTR: &[u8] = b"#[cfg(test)]";
    let mut bytes = blanked.as_bytes().to_vec();
    let mut i = 0;
    while i + ATTR.len() <= bytes.len() {
        if &bytes[i..i + ATTR.len()] == ATTR {
            let end = cfg_test_item_end(&bytes, i + ATTR.len());
            for byte in &mut bytes[i..end] {
                if *byte != b'\n' {
                    *byte = b' ';
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

fn count_in(text: &str) -> Counts {
    let blanked = blank_literals(text);
    let shipped = blank_cfg_test(&blanked);
    let b = shipped.as_bytes();
    let mut counts = Counts::default();

    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"let _ =") && (i == 0 || !is_ident(b[i - 1])) {
            counts.let_underscores += 1;
            i += 7;
            continue;
        }
        i += 1;
    }

    let (mut paren, mut bracket) = (0usize, 0usize);
    let mut stmt_start = 0usize;
    for (idx, &byte) in b.iter().enumerate() {
        match byte {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'{' | b'}' if paren == 0 && bracket == 0 => stmt_start = idx + 1,
            b';' if paren == 0 && bracket == 0 => {
                let stmt = shipped[stmt_start..idx].trim();
                stmt_start = idx + 1;
                if stmt.ends_with(".ok()") && !is_bound_or_returned(stmt) {
                    counts.bare_oks += 1;
                }
            }
            _ => {}
        }
    }

    counts
}
