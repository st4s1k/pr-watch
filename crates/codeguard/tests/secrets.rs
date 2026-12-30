use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SKIP_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "ico", "icns", "svg", "ttf", "otf", "woff", "woff2",
    "lock", "pdf", "dmg", "zip", "gz", "tar",
];

const ALLOWED: &[&str] = &[
    "crates/features/activity/src/tests/bundle.rs",
    "crates/features/chat/src/tests/session.rs",
    "crates/types/src/tests/redact.rs",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn tracked_files(root: &Path) -> Vec<String> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .expect("git ls-files");
    assert!(out.status.success(), "git ls-files failed");
    out.stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect()
}

fn shannon_entropy(value: &str) -> f64 {
    let total = f64::from(u32::try_from(value.len()).unwrap_or(u32::MAX));
    if total == 0.0 {
        return 0.0;
    }
    let mut counts: BTreeMap<u8, u32> = BTreeMap::new();
    for b in value.bytes() {
        *counts.entry(b).or_insert(0) += 1;
    }
    counts.values().fold(0.0, |acc, &n| {
        let p = f64::from(n) / total;
        acc - p * p.log2()
    })
}

fn has_mixed_classes(value: &str) -> bool {
    let lower = value.bytes().any(|b| b.is_ascii_lowercase());
    let upper = value.bytes().any(|b| b.is_ascii_uppercase());
    let digit = value.bytes().any(|b| b.is_ascii_digit());
    usize::from(lower) + usize::from(upper) + usize::from(digit) >= 2
}

struct Scanner {
    generic: Regex,
    provider: Regex,
    private_key: Regex,
}

impl Scanner {
    fn new() -> Self {
        let generic = Regex::new(
            r#"(?i)(?:^|[^A-Za-z0-9_]|\\[nrt])(?:api[_-]?key|access[_-]?token|auth[_-]?token|secret[_-]?key|token|secret)\s*[:=]\s*["']?([A-Za-z0-9_\-]{12,})["']?"#,
        )
        .expect("generic regex");
        let provider = Regex::new(concat!(
            r"(?:gh[pousr]_([A-Za-z0-9]{20,})",
            r"|github_pat_([A-Za-z0-9_]{20,})",
            r"|sk-(?:ant|proj)-([A-Za-z0-9_\-]{20,})",
            r"|xox[baprs]-([A-Za-z0-9\-]{20,})",
            r"|AKIA([0-9A-Z]{16}))",
        ))
        .expect("provider regex");
        let private_key = Regex::new(concat!(
            "-----BEGIN ",
            "(?:RSA |EC |OPENSSH |DSA )?",
            "PRIVATE KEY-----",
        ))
        .expect("private key regex");
        Self {
            generic,
            provider,
            private_key,
        }
    }

    fn hits_in(&self, text: &str) -> Vec<(usize, String)> {
        let mut hits = Vec::new();
        for (idx, line) in text.lines().enumerate() {
            if self.private_key.is_match(line) {
                hits.push((idx + 1, "private-key".to_string()));
                continue;
            }
            let mut matched_provider = false;
            for caps in self.provider.captures_iter(line) {
                let body = (1..=5).find_map(|i| caps.get(i)).map(|m| m.as_str());
                if body.is_some_and(|v| has_mixed_classes(v) && shannon_entropy(v) >= 3.5) {
                    let whole = caps.get(0).map_or("", |m| m.as_str());
                    hits.push((idx + 1, format!("provider secret ({})", &whole[..8])));
                    matched_provider = true;
                }
            }
            if matched_provider {
                continue;
            }
            for caps in self.generic.captures_iter(line) {
                let value = &caps[1];
                if has_mixed_classes(value) && shannon_entropy(value) >= 3.5 {
                    hits.push((idx + 1, "generic-api-key".to_string()));
                }
            }
        }
        hits
    }
}

fn should_skip(path: &str) -> bool {
    if path == "crates/codeguard/tests/secrets.rs" {
        return true;
    }
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| SKIP_EXTS.iter().any(|skip| ext.eq_ignore_ascii_case(skip)))
}

#[test]
fn planted_secrets_are_detected_and_plain_text_passes() {
    let scanner = Scanner::new();
    let sample_token = concat!("TOK", "EN=", "Zx81", "QpLm", "92Ab");
    let sample_gh = concat!("gh", "p_", "1234567890abcdefghij1234567890abcdef");
    let bad = format!("start\n{sample_token}\n{sample_gh}\nend\n");
    let hits = scanner.hits_in(&bad);
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert_eq!(hits[0].0, 2);
    assert_eq!(hits[1].0, 3);

    let ok = "start\nsecond line\ntoken = placeholder\nend\n";
    let ok_hits = scanner.hits_in(ok);
    assert!(ok_hits.is_empty(), "{ok_hits:?}");
}

#[test]
fn no_secrets_in_tracked_files() {
    let root = repo_root();
    let scanner = Scanner::new();
    let allowed: BTreeSet<&str> = ALLOWED.iter().copied().collect();
    let mut found = Vec::new();
    for path in tracked_files(&root) {
        if should_skip(&path) || allowed.contains(path.as_str()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(root.join(&path)) else {
            continue;
        };
        for (line, kind) in scanner.hits_in(&text) {
            found.push(format!("{path}:{line}: {kind}"));
        }
    }
    assert!(
        found.is_empty(),
        "possible secrets in tracked files:\n{}",
        found.join("\n")
    );
}
