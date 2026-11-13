//! The code's shape holds a ratchet (DECISIONS "The code is types with methods", "The architecture check is never raised"):
//! per crate, the loose functions that take the state folder, a connection, a `Ctx`, a repo or a card first; the
//! collection aliases; the functions that take a tuple; and the layout (`code_layout.rs`): the files that hold no type and
//! the impl blocks outside the file of their type. The counts only go down.
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tracked() -> Vec<String> {
    let listed = Command::new("git")
        .arg("-C")
        .arg(root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git runs");
    assert!(listed.status.success(), "git ls-files failed");
    String::from_utf8(listed.stdout)
        .unwrap()
        .split('\0')
        .filter(|path| !path.is_empty() && root().join(path).is_file())
        .map(String::from)
        .collect()
}

/// The crate key (its folder name) and the file's path for a tracked source file, none for the rest.
fn crate_of(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    let (name, rest) = match parts.as_slice() {
        ["crates", "features", name, rest @ ..] => (name, rest),
        ["crates", name, rest @ ..] => (name, rest),
        _ => return None,
    };
    let in_src = rest.first() == Some(&"src") && path.ends_with(".rs");
    let is_test = rest
        .iter()
        .any(|part| *part == "tests" || *part == "tests.rs");
    (in_src && !is_test).then(|| name.to_string())
}

/// Crate key, file path and text of each tracked source file under `crates/*/src` and `crates/features/*/src`.
pub(crate) fn sources() -> Vec<(String, String, String)> {
    tracked()
        .into_iter()
        .filter_map(|path| {
            let key = crate_of(&path)?;
            let text = std::fs::read_to_string(root().join(&path)).ok()?;
            Some((key, path, text))
        })
        .collect()
}

fn blank(bytes: &mut [u8], from: usize, to: usize) {
    let end = to.min(bytes.len());
    for byte in &mut bytes[from..end] {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The end of the string, comment or char that starts at `i`, or none when `i` starts none of them.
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

/// The index after the `}` that closes the first `{` from `from`, or after a `;` that comes first.
fn item_end(c: &[u8], from: usize) -> usize {
    let mut depth = 0;
    for (k, byte) in c.iter().enumerate().skip(from) {
        match byte {
            b';' if depth == 0 => return k + 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
    }
    c.len()
}

/// The text with comments, strings and chars blanked to spaces, and each `#[cfg(test)]` item gone; lines are kept.
pub(crate) fn code(text: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    let source = bytes.clone();
    let mut i = 0;
    while i < source.len() {
        match literal_end(&source, i) {
            Some(end) => {
                blank(&mut bytes, i, end);
                i = end.max(i + 1);
            }
            None => i += 1,
        }
    }
    let mut from = 0;
    while let Some(at) = find(&bytes, b"#[cfg(test)]", from) {
        let end = item_end(&bytes, at + 12);
        blank(&mut bytes, at, end);
        from = end;
    }
    String::from_utf8(bytes).expect("blanking keeps whole characters")
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|k| k + from)
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Impl,
    Module,
    Other,
}

fn block_of(header: &str) -> Block {
    let first = header
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .find(|w| {
            matches!(
                *w,
                "fn" | "impl" | "trait" | "mod" | "struct" | "enum" | "union"
            )
        });
    match first {
        Some("impl" | "trait") => Block::Impl,
        Some("mod") => Block::Module,
        _ => Block::Other,
    }
}

/// What the shape scan found: each place is `file:line name`.
#[derive(Default)]
pub(crate) struct Counts {
    pub context_first: Vec<String>,
    pub collection_aliases: Vec<String>,
    pub tuple_args: Vec<String>,
    pub files_without_type: Vec<String>,
    pub impls_outside_type_file: Vec<String>,
    pub fat_libs: Vec<String>,
    pub inline_tests: Vec<String>,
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

fn ident_at(b: &[u8], i: usize) -> &str {
    let end = (i..b.len()).find(|k| !is_ident(b[*k])).unwrap_or(b.len());
    std::str::from_utf8(&b[i..end]).unwrap_or("")
}

/// The text of the parens that open at `open`, and the index after the closing one.
fn parens(b: &[u8], open: usize) -> (&str, usize) {
    let mut depth = 0;
    for k in open..b.len() {
        match b[k] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return (std::str::from_utf8(&b[open + 1..k]).unwrap_or(""), k + 1);
                }
            }
            _ => {}
        }
    }
    ("", b.len())
}

/// Split at the commas that sit outside every bracket and `<>`.
fn top_level_split(text: &str, sep: u8) -> Vec<&str> {
    let b = text.as_bytes();
    let (mut depth, mut from, mut parts) = (0i32, 0, Vec::new());
    for k in 0..b.len() {
        match b[k] {
            b'(' | b'[' | b'{' | b'<' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'>' if k > 0 && b[k - 1] != b'-' => depth -= 1,
            c if c == sep
                && depth == 0
                && !(sep == b':'
                    && (b.get(k + 1) == Some(&b':') || (k > 0 && b[k - 1] == b':'))) =>
            {
                parts.push(&text[from..k]);
                from = k + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    parts
}

/// The type or pattern without its `&`, lifetime and `mut`.
fn bare(text: &str) -> (bool, &str) {
    let mut rest = text.trim();
    let by_ref = rest.starts_with('&');
    rest = rest.trim_start_matches('&').trim_start();
    if rest.starts_with('\'') {
        rest = rest
            .split_once(char::is_whitespace)
            .map_or("", |(_, r)| r)
            .trim_start();
    }
    (by_ref, rest.strip_prefix("mut ").unwrap_or(rest).trim())
}

fn is_context(pattern: &str, ty: &str) -> bool {
    let (by_ref, name) = bare(ty);
    let last = name
        .split('<')
        .next()
        .unwrap_or("")
        .rsplit("::")
        .next()
        .unwrap_or("");
    match last {
        "Ctx" => true,
        "Connection" | "Repo" | "Git" | "Jira" | "Card" | "StateDir" => by_ref,
        "Path" | "PathBuf" => bare(pattern).1 == "state_dir",
        _ => false,
    }
}

fn is_tuple(ty: &str) -> bool {
    let (_, rest) = bare(ty);
    rest.starts_with('(') && !rest[1..].trim_start().starts_with(')')
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| w == word)
}

/// A `fn` at `at`: its name, params and the text of its return type, or none when it is a pointer type.
fn signature(code: &str, at: usize) -> Option<(&str, Vec<&str>, &str)> {
    let b = code.as_bytes();
    let start = skip_space(b, at + 2);
    let name = ident_at(b, start);
    if name.is_empty() {
        return None;
    }
    let mut k = skip_space(b, start + name.len());
    if b.get(k) == Some(&b'<') {
        let mut depth = 0;
        while k < b.len() {
            match b[k] {
                b'<' => depth += 1,
                b'>' if b[k - 1] != b'-' => depth -= 1,
                _ => {}
            }
            k += 1;
            if depth == 0 {
                break;
            }
        }
        k = skip_space(b, k);
    }
    if b.get(k) != Some(&b'(') {
        return None;
    }
    let (inner, after) = parens(b, k);
    let ret_end = code[after..]
        .find(['{', ';'])
        .map_or(code.len(), |e| after + e);
    Some((name, top_level_split(inner, b','), &code[after..ret_end]))
}

/// The three counts of one file's blanked code.
pub(crate) fn shape(file: &str, code: &str) -> Counts {
    let b = code.as_bytes();
    let (mut found, mut stack, mut head, mut line) = (Counts::default(), Vec::new(), 0, 1);
    for i in 0..b.len() {
        match b[i] {
            b'\n' => line += 1,
            b'{' => {
                stack.push(block_of(&code[head..i]));
                head = i + 1;
            }
            b'}' => {
                stack.pop();
                head = i + 1;
            }
            b';' => head = i + 1,
            _ if starts_word(b, i, "fn") => {
                let Some((name, params, ret)) = signature(code, i) else {
                    continue;
                };
                let place = format!("{file}:{line} {name}");
                let split: Vec<(&str, &str)> = params
                    .iter()
                    .filter(|p| !p.trim().is_empty())
                    .filter_map(|p| {
                        let parts = top_level_split(p, b':');
                        (parts.len() > 1).then(|| (parts[0], p[parts[0].len() + 1..].trim()))
                    })
                    .collect();
                if split.iter().any(|(_, ty)| is_tuple(ty)) {
                    found.tuple_args.push(place.clone());
                }
                let loose = stack.iter().all(|block| *block == Block::Module);
                let own_word = !matches!(name, "main" | "register") && !has_word(ret, "Reply");
                if let (true, true, Some((pattern, ty))) = (loose, own_word, split.first()) {
                    if is_context(pattern, ty) {
                        found.context_first.push(place);
                    }
                }
            }
            _ if starts_word(b, i, "type") && !stack.contains(&Block::Impl) => {
                let name_at = skip_space(b, i + 4);
                let name = ident_at(b, name_at);
                let eq = skip_space(b, name_at + name.len());
                if b.get(eq) != Some(&b'=') {
                    continue;
                }
                let start = skip_space(b, eq + 1);
                let end = (start..b.len())
                    .find(|k| !is_ident(b[*k]) && b[*k] != b':')
                    .unwrap_or(b.len());
                let last = code[start..end].rsplit("::").next().unwrap_or("");
                if b.get(end) == Some(&b'<') && matches!(last, "Vec" | "HashMap" | "BTreeMap") {
                    found
                        .collection_aliases
                        .push(format!("{file}:{line} {name}"));
                }
            }
            _ => {}
        }
    }
    found
}

/// What the maintainer must read when a count is off.
pub(crate) const NOBODY: &str = "Write the type, not the function: a method on the type that owns the state folder, \
connection, Ctx, repo or card (DECISIONS \"The code is types with methods\"). Nobody raises a number (DECISIONS \
\"The architecture check is never raised\").";

/// A failure line for one count: above its baseline names the first three places, below says to lower it.
pub(crate) fn off_line(
    name: &str,
    what: &str,
    now: usize,
    was: usize,
    places: &[String],
) -> Option<String> {
    if now > was {
        let first: Vec<&str> = places.iter().take(3).map(String::as_str).collect();
        Some(format!(
            "`{name}` has {now} `{what}`, baseline {was}: {}",
            first.join(", ")
        ))
    } else if now < was {
        Some(format!(
            "lower `{name}.{what}` to {now} in the baseline file in this change"
        ))
    } else {
        None
    }
}

type Numbers = BTreeMap<String, BTreeMap<&'static str, usize>>;

fn totals() -> (Numbers, BTreeMap<String, Counts>) {
    let mut found: BTreeMap<String, Counts> = BTreeMap::new();
    for (key, path, text) in sources() {
        let one = shape(&path, &code(&text));
        let all = found.entry(key).or_default();
        all.context_first.extend(one.context_first);
        all.collection_aliases.extend(one.collection_aliases);
        all.tuple_args.extend(one.tuple_args);
    }
    for (key, layout) in super::code_layout::layouts() {
        let all = found.entry(key).or_default();
        all.files_without_type = layout.files_without_type;
        all.impls_outside_type_file = layout.impls_outside_type_file;
        all.fat_libs = layout.fat_libs;
        all.inline_tests = layout.inline_tests;
    }
    let numbers = found
        .iter()
        .map(|(key, c)| {
            let row = BTreeMap::from([
                ("context_first", c.context_first.len()),
                ("collection_aliases", c.collection_aliases.len()),
                ("tuple_args", c.tuple_args.len()),
                ("files_without_type", c.files_without_type.len()),
                ("impls_outside_type_file", c.impls_outside_type_file.len()),
                ("fat_libs", c.fat_libs.len()),
                ("inline_tests", c.inline_tests.len()),
            ]);
            (key.clone(), row)
        })
        .filter(|(_, row)| row.values().any(|n| *n > 0))
        .collect();
    (numbers, found)
}

#[test]
fn a_planted_shape_is_counted() {
    let text = r#"
fn a(state_dir: &Path) {}
impl Thing { fn a2(state_dir: &Path) {} }
fn main(ctx: &Ctx) {}
fn w(ctx: &Ctx) -> Reply { let s = "{"; let c = '{'; }
#[cfg(test)]
mod t { fn b(conn: &Connection) {} }
type Rows = Vec<Row>;
fn c(x: (u8, u8)) {}
fn d(dir: &StateDir) {}
"#;
    let found = shape("x.rs", &code(text));
    assert_eq!(found.context_first, vec!["x.rs:2 a", "x.rs:10 d"]);
    assert_eq!(found.collection_aliases, vec!["x.rs:8 Rows"]);
    assert_eq!(found.tuple_args, vec!["x.rs:9 c"]);
}

#[test]
fn each_crate_holds_its_baseline() {
    let (numbers, found) = totals();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testsuite/code_shape.json");
    let baseline: Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap_or_else(|_| "{}".into()))
            .unwrap();
    let mut lines = Vec::new();
    for (key, row) in &numbers {
        for (what, now) in row {
            let was = baseline[key][what].as_u64().unwrap_or(0) as usize;
            let places = match *what {
                "context_first" => &found[key].context_first,
                "collection_aliases" => &found[key].collection_aliases,
                "files_without_type" => &found[key].files_without_type,
                "impls_outside_type_file" => &found[key].impls_outside_type_file,
                "fat_libs" => &found[key].fat_libs,
                "inline_tests" => &found[key].inline_tests,
                _ => &found[key].tuple_args,
            };
            lines.extend(off_line(key, what, *now, was, places));
        }
    }
    for (key, row) in baseline.as_object().unwrap() {
        for (what, was) in row.as_object().unwrap() {
            if !numbers
                .get(key)
                .is_some_and(|r| r.contains_key(what.as_str()))
                && was.as_u64() != Some(0)
            {
                lines.push(format!(
                    "lower `{key}.{what}` to 0 in the baseline file in this change"
                ));
            }
        }
    }
    assert!(
        lines.is_empty(),
        "{}\n{NOBODY}\nThe baseline now:\n{}",
        lines.join("\n"),
        serde_json::to_string_pretty(&numbers).unwrap()
    );
}
