// Every shared part exposed by the devboard wrappers (defined directly or re-exported from `prw-ui`) stays in the parts sheet.
use std::fs;
use std::path::Path;

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Public functions defined in `text` (`pub fn`, `pub const fn`) or re-exported by `pub use` (lowercase names; types start uppercase)
fn exported_fns(text: &str) -> Vec<String> {
    let code: String = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut names = vec![];
    for line in code.lines() {
        let trimmed = line.trim_start();
        let rest = trimmed
            .strip_prefix("pub fn ")
            .or_else(|| trimmed.strip_prefix("pub const fn "));
        if let Some(rest) = rest {
            let name: String = rest.chars().take_while(|&c| is_word(c)).collect();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    let mut rest = code.as_str();
    while let Some(at) = rest.find("pub use ") {
        let after = &rest[at + "pub use ".len()..];
        let Some(end) = after.find(';') else { break };
        let stmt = &after[..end];
        let items: Vec<&str> = match (stmt.find('{'), stmt.rfind('}')) {
            (Some(open), Some(close)) if open < close => stmt[open + 1..close].split(',').collect(),
            _ => vec![stmt],
        };
        for item in items {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let picked = item
                .rsplit_once(" as ")
                .map(|(_, alias)| alias.trim())
                .unwrap_or_else(|| item.rsplit("::").next().unwrap_or("").trim());
            let name: String = picked.chars().take_while(|&c| is_word(c)).collect();
            if name.starts_with(|c: char| c.is_ascii_lowercase()) && name != "self" {
                names.push(name);
            }
        }
        rest = &after[end + 1..];
    }
    names
}

#[test]
fn every_shared_part_is_in_the_sheet() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let sheet = fs::read_to_string(src.join("partsheet.rs")).unwrap();
    // helpers with nothing of their own to see: the table's own reads and its inset
    const LEFT_OUT: [&str; 14] = [
        "start",
        "drawn",
        "record",
        "fact",
        "fill",
        "face_width",
        "widest_face",
        "sized",
        "grid_least",
        "head_cell",
        "shown",
        "hovered_row",
        "jump_to",
        "inset",
    ];
    let mut missing = vec![];
    for file in ["parts.rs", "controls.rs", "tables.rs"] {
        for name in exported_fns(&fs::read_to_string(src.join(file)).unwrap()) {
            let named = sheet.match_indices(&name).any(|(at, _)| {
                !sheet[..at].ends_with(is_word) && !sheet[at + name.len()..].starts_with(is_word)
            });
            if !named && !LEFT_OUT.contains(&name.as_str()) {
                missing.push(format!("{file}: {name}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "shared parts missing from partsheet.rs: {missing:?}"
    );
}

#[test]
fn re_exported_parts_are_found_and_types_are_skipped() {
    let sample = r#"
pub use prw_ui::controls::{
    checkbox, dot, switch as toggle, Barred, Kind,
};
pub use prw_ui::parts::pill;
impl Controls {
    pub fn action() {}
}
"#;
    assert_eq!(
        exported_fns(sample),
        ["action", "checkbox", "dot", "toggle", "pill"]
    );
}
