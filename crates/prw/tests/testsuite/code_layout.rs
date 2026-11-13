//! The layout counts of the shape ratchet (DECISIONS "The code is types with methods", its Then of 2026-11-13): per
//! crate, the source files that declare no type, and the impl blocks that sit outside the file of their type.
//! The counts only go down.
use super::code_shape::{code, sources};
use std::collections::BTreeMap;

/// Files that list modules only, so they hold no type by their job.
const LISTS: [&str; 3] = ["lib.rs", "main.rs", "mod.rs"];

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The identifier that starts at `i`.
fn ident_at(b: &[u8], i: usize) -> &str {
    let end = (i..b.len()).find(|k| !is_ident(b[*k])).unwrap_or(b.len());
    std::str::from_utf8(&b[i..end]).unwrap_or("")
}

fn starts_word(b: &[u8], i: usize, word: &str) -> bool {
    b[i..].starts_with(word.as_bytes())
        && (i == 0 || !is_ident(b[i - 1]))
        && b.get(i + word.len())
            .is_some_and(|next| next.is_ascii_whitespace())
}

fn skip_space(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// The type an impl header names: `impl<T> Trait for Type<T> where ...` gives `Type`.
fn impl_target(header: &str) -> &str {
    let mut rest = header
        .trim_start()
        .strip_prefix("impl")
        .unwrap_or("")
        .trim_start();
    if rest.starts_with('<') {
        let mut depth = 0;
        for (at, byte) in rest.bytes().enumerate() {
            match byte {
                b'<' => depth += 1,
                b'>' if at > 0 && rest.as_bytes()[at - 1] != b'-' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                rest = rest[at + 1..].trim_start();
                break;
            }
        }
    }
    let target = rest
        .find(" for ")
        .map_or(rest, |at| rest[at + 5..].trim_start());
    let target = target.trim_start_matches('&').trim_start();
    let target = target.strip_prefix("dyn ").unwrap_or(target);
    let path = target.split(['<', ' ', '\n', '{']).next().unwrap_or("");
    path.rsplit("::").next().unwrap_or("")
}

/// What one file declares: the types it defines and the impl blocks it holds (target, line).
#[derive(Default)]
pub(crate) struct Declared {
    pub types: Vec<String>,
    pub impls: Vec<(String, usize)>,
    /// The file holds nothing but `use`, `mod` and attributes.
    pub thin: bool,
    /// The file holds a test module in its own text, not a `mod tests;` line.
    pub inline_tests: bool,
}

/// Whether the raw text has a test module in its own text: a `#[cfg(...test...)]` attribute, then a `mod name {` at
/// column 0 (`pub` allowed). A `mod tests;` line, and a module that is no test, do not count.
fn has_inline_tests(text: &str) -> bool {
    let mut after_test_cfg = false;
    for line in text.lines() {
        if line.starts_with("#[cfg(") && line.contains("test") {
            after_test_cfg = true;
        } else if !line.starts_with("#[") {
            let item = line.strip_prefix("pub").map_or(line, |rest| {
                let rest = rest.trim_start();
                rest.strip_prefix('(')
                    .and_then(|inner| inner.split_once(')'))
                    .map_or(rest, |(_, after)| after.trim_start())
            });
            if after_test_cfg && item.starts_with("mod ") && line.trim_end().ends_with('{') {
                return true;
            }
            after_test_cfg = false;
        }
    }
    false
}

/// The types and impl blocks at module level of one file's text.
pub(crate) fn declared(text: &str) -> Declared {
    let code = &code(text);
    let b = code.as_bytes();
    let (mut found, mut depth, mut line) = (Declared::default(), 0usize, 1);
    for i in 0..b.len() {
        match b[i] {
            b'\n' => line += 1,
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => {
                for word in ["struct", "enum", "union", "trait"] {
                    if starts_word(b, i, word) {
                        let name = ident_at(b, skip_space(b, i + word.len()));
                        if !name.is_empty() {
                            found.types.push(name.to_string());
                        }
                    }
                }
                for word in ["states!(", "events!("] {
                    if b[i..].starts_with(word.as_bytes()) && (i == 0 || !is_ident(b[i - 1])) {
                        let name = ident_at(b, skip_space(b, i + word.len()));
                        if !name.is_empty() {
                            found.types.push(name.to_string());
                        }
                    }
                }
                if starts_impl(b, i) {
                    let end = (i..b.len()).find(|k| b[*k] == b'{').unwrap_or(b.len());
                    let target = impl_target(&code[i..end]);
                    if !target.is_empty() {
                        found.impls.push((target.to_string(), line));
                    }
                }
            }
            _ => {}
        }
    }
    found.thin = is_thin(code);
    found.inline_tests = has_inline_tests(text);
    found
}

/// Whether the blanked code is only `use` and `mod` items and attributes: a `lib.rs` of that is its module list.
fn is_thin(code: &str) -> bool {
    let b = code.as_bytes();
    let (mut bare, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let bracket = skip_space(b, i + 1 + usize::from(b.get(i + 1) == Some(&b'!')));
        if b[i] == b'#' && b.get(bracket) == Some(&b'[') {
            i = bracket;
            let mut depth = 0;
            while i < b.len() {
                match b[i] {
                    b'[' => depth += 1,
                    b']' => depth -= 1,
                    _ => {}
                }
                i += 1;
                if depth == 0 {
                    break;
                }
            }
            continue;
        }
        bare.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bare).split(';').all(|item| {
        let item = item.trim();
        let item = item.strip_prefix("pub").map_or(item, |rest| {
            let rest = rest.trim_start();
            rest.strip_prefix('(')
                .and_then(|inner| inner.split_once(')'))
                .map_or(rest, |(_, after)| after.trim_start())
        });
        item.is_empty() || item.starts_with("use ") || item.starts_with("mod ")
    })
}

/// An `impl` item at `i`: the word, not a `-> impl Trait` or `x: impl Trait`, so an item start comes before it.
fn starts_impl(b: &[u8], i: usize) -> bool {
    let word = starts_word(b, i, "impl")
        || (b[i..].starts_with(b"impl<") && (i == 0 || !is_ident(b[i - 1])));
    let before = b[..i].iter().rev().find(|byte| !byte.is_ascii_whitespace());
    word && matches!(before, None | Some(b'}' | b';' | b']'))
}

/// The layout counts of one crate: each place is `file:line name`.
#[derive(Default)]
pub(crate) struct Layout {
    pub files_without_type: Vec<String>,
    pub fat_libs: Vec<String>,
    pub impls_outside_type_file: Vec<String>,
    pub inline_tests: Vec<String>,
}

/// The layout counts per crate.
pub(crate) fn layouts() -> BTreeMap<String, Layout> {
    let mut by_crate: BTreeMap<String, Vec<(String, Declared)>> = BTreeMap::new();
    for (key, path, text) in sources() {
        by_crate
            .entry(key)
            .or_default()
            .push((path, declared(&text)));
    }
    by_crate
        .into_iter()
        .map(|(key, files)| (key, layout_of(&files)))
        .collect()
}

fn layout_of(files: &[(String, Declared)]) -> Layout {
    let mut homes: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (path, one) in files {
        for name in &one.types {
            homes.entry(name).or_default().push(path);
        }
    }
    let mut layout = Layout::default();
    for (path, one) in files {
        let list = LISTS.iter().any(|name| path.ends_with(&format!("/{name}")));
        if one.types.is_empty() && !list {
            layout.files_without_type.push(path.clone());
        }
        if one.inline_tests {
            layout.inline_tests.push(path.clone());
        }
        if path.ends_with("/src/lib.rs") && !one.thin {
            layout.fat_libs.push(path.clone());
        }
        for (target, line) in &one.impls {
            if homes
                .get(target.as_str())
                .is_some_and(|at| !at.contains(&path.as_str()))
            {
                layout
                    .impls_outside_type_file
                    .push(format!("{path}:{line} {target}"));
            }
        }
    }
    layout
}

#[test]
fn a_planted_layout_is_counted() {
    let own = declared(
        "pub struct Card { a: u8 }\nstates!(Mood { Happy });\nevents!(\n    /// Words.\n    Say { A = \"a\" }\n);\nimpl Card { fn a(&self) {} }\nimpl<T> Show for Card<T> where T: Ord {}\nimpl<'a> Card<'a> {}\nimpl Show for &Card {}\nfn it() -> impl Iterator {}\nfn put(x: impl Into<String>) {}\n\
         mod inner { struct Hidden; impl Hidden {} }\n#[cfg(test)]\nmod t { struct Fake; }\n",
    );
    assert_eq!(own.types, vec!["Card", "Mood", "Say"]);
    assert_eq!(
        own.impls,
        vec![
            ("Card".to_string(), 7),
            ("Card".to_string(), 8),
            ("Card".to_string(), 9),
            ("Card".to_string(), 10)
        ]
    );
    let files = vec![
        ("crates/x/src/card.rs".to_string(), own),
        (
            "crates/x/src/look.rs".to_string(),
            declared("impl Card { fn b(&self) {} }\nimpl Show for Vec<u8> {}\n"),
        ),
        ("crates/x/src/lib.rs".to_string(), declared("mod card;\n")),
    ];
    assert!(
        layout_of(&files).fat_libs.is_empty(),
        "a short lib.rs is thin"
    );
    let found = layout_of(&files);
    assert_eq!(
        found.impls_outside_type_file,
        vec!["crates/x/src/look.rs:1 Card"]
    );
    assert_eq!(found.files_without_type, vec!["crates/x/src/look.rs"]);
    let tests: Vec<_> = [
        (
            "kept",
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n",
        ),
        (
            "moved",
            "#[cfg(test)]\n#[path = \"tests/moved.rs\"]\nmod tests;\n",
        ),
        ("sealed", "mod sealed {\n    pub struct Key;\n}\n"),
        (
            "public",
            "#[cfg(test)]\npub mod tests {\n    fn t() {}\n}\n",
        ),
        (
            "crate_wide",
            "#[cfg(all(test, unix))]\npub(crate) mod tests {\n}\n",
        ),
    ]
    .into_iter()
    .map(|(name, text)| (format!("crates/x/src/{name}.rs"), declared(text)))
    .collect();
    assert_eq!(
        layout_of(&tests).inline_tests,
        vec![
            "crates/x/src/kept.rs",
            "crates/x/src/public.rs",
            "crates/x/src/crate_wide.rs"
        ]
    );
    let long = vec![(
        "crates/x/src/lib.rs".to_string(),
        declared("#![deny(x)]\npub mod a;\npub use a::{b,\n c};\nfn f() {}\n"),
    )];
    assert_eq!(layout_of(&long).fat_libs, vec!["crates/x/src/lib.rs"]);
    let list = vec![(
        "crates/x/src/lib.rs".to_string(),
        declared("#![deny(x)]\n#[cfg(unix)]\npub(crate) mod a;\npub use a::{b,\n c};\nuse d;\n"),
    )];
    assert!(layout_of(&list).fat_libs.is_empty(), "a mod list is thin");
}
