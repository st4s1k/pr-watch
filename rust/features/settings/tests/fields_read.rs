//! Every setting on the Settings page is read by code. Code reads a field by its last name under its parent
//! (`number(&review, "max_lines")`), so the test looks for that name in quotes, outside settings/ and pages/.
use std::fs;
use std::path::Path;

use prw_settings::fields::FIELDS;

/// Fields nothing reads yet. It may only shrink: a field leaves it when code reads it (the test says so).
const UNREAD: &[&str] = &[
    "auto_review.session_minutes",
    "auto_review.quiet_minutes",
    "review_level",
    "merged_keep",
    "update_branch",
];

fn sources(dir: &Path, found: &mut Vec<String>) {
    let skip = ["target", "tests", "settings", "pages"];
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !skip.contains(&name.as_str()) {
                sources(&path, found);
            }
        } else if name.ends_with(".rs") {
            found.push(fs::read_to_string(&path).unwrap());
        }
    }
}

#[test]
fn every_setting_is_read_by_code_outside_settings_and_pages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut code = Vec::new();
    for part in ["core", "features", "host", "prw"] {
        sources(&root.join(part), &mut code);
    }
    let code = code.join("\n");
    let mut wrong = Vec::new();
    for field in &FIELDS {
        let last = field.key.rsplit('.').next().unwrap();
        let read = code.contains(&format!("\"{last}\""));
        let listed = UNREAD.contains(&field.key);
        if !read && !listed {
            wrong.push(format!(
                "{} is read by no code: use it or remove it",
                field.key
            ));
        }
        if read && listed {
            wrong.push(format!("{} is read now: take it off UNREAD", field.key));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
