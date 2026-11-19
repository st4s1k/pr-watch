// The devboard keeps to its shared parts: outside theme.rs and tables.rs, no file adds a raw colour, a raw size in a layout
// call or a hand-built table (`TableBuilder::new`), except the files and counts in KEPT. The list only shrinks: a lower
// count must be written down, and a file not on it breaks the rule at once. Read from the sources, as the page's
// `page_rules` does.
use std::fs;
use std::path::{Path, PathBuf};

/// (file under board-window/, raw colours, raw sizes, hand-built tables): today's counts
const KEPT: &[(&str, usize, usize, usize)] = &[
    ("src/board.rs", 0, 2, 0),
    ("src/cards.rs", 0, 5, 0),
    ("src/cells.rs", 0, 5, 0),
    ("src/confirm.rs", 0, 2, 0),
    ("src/controls.rs", 2, 5, 0),
    ("src/dayview.rs", 0, 4, 0),
    ("src/flight.rs", 0, 8, 0),
    ("src/gatebox.rs", 4, 9, 0),
    ("src/header.rs", 0, 2, 0),
    ("src/icons.rs", 0, 2, 0),
    ("src/jobs.rs", 0, 2, 1),
    ("src/jobset.rs", 0, 3, 2),
    ("src/lane.rs", 0, 1, 0),
    ("src/limitmarks.rs", 1, 0, 0),
    ("src/loadmeter.rs", 0, 2, 0),
    ("src/notes.rs", 0, 1, 0),
    ("src/parts.rs", 0, 4, 0),
    ("src/quota.rs", 0, 1, 0),
    ("src/restart.rs", 0, 3, 0),
    ("src/rowmenu.rs", 0, 2, 0),
    ("src/runners.rs", 0, 8, 1),
    ("src/sessionrow.rs", 1, 1, 0),
    ("src/sessionview.rs", 0, 2, 0),
    ("src/settings.rs", 0, 3, 3),
    ("src/side.rs", 0, 1, 0),
    ("src/status.rs", 0, 3, 0),
    ("src/testruns.rs", 0, 1, 0),
    ("src/topicscard.rs", 0, 5, 0),
    ("src/uikitbutton.rs", 0, 1, 0),
    ("src/usage.rs", 0, 5, 0),
    ("src/weekchart.rs", 1, 3, 0),
    ("src/wheel.rs", 0, 1, 0),
    ("src/widths.rs", 1, 1, 0),
];

/// The layout calls whose first argument is a size
const SIZED: [&str; 25] = [
    "add_space", "vec2", "splat", "symmetric", "same", "image", "spinner", "desired_height", "desired_width",
    "min_col_width", "set_min_width", "set_min_height", "at_least", "at_most", "initial", "exact", "monospace",
    "proportional", "regular", "semibold", "corner_radius", "shrink", "expand", "shrink2", "expand2",
];

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `rest` starts with a number: "12", "-3.5", "0.5"
fn starts_with_number(rest: &str) -> bool {
    let rest = rest.trim_start().trim_start_matches('-');
    rest.starts_with(|c: char| c.is_ascii_digit())
}

/// The raw colours, raw sizes and hand-built tables in `text`
fn count(text: &str) -> (usize, usize, usize) {
    let code: String = text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    let mut colours = code.matches("Color32::from_").count();
    for (at, _) in code.match_indices("Color32::") {
        let name: String = code[at + 9..].chars().take_while(|&c| is_word(c)).collect();
        if !name.is_empty() && name == name.to_uppercase() && name != "TRANSPARENT" {
            colours += 1;
        }
    }
    let mut sizes = 0;
    for name in SIZED {
        for (at, _) in code.match_indices(&format!("{name}(")) {
            if code[..at].ends_with(is_word) {
                continue; // part of a longer name
            }
            let args = &code[at + name.len() + 1..];
            let args = args.trim_start();
            let args = args.strip_prefix("ui,").unwrap_or(args); // an `add_space(ui, 4.0)` style call
            sizes += starts_with_number(args) as usize;
        }
    }
    for spacing in ["item_spacing = ", "item_spacing.x = ", "item_spacing.y = "] {
        sizes += code.match_indices(spacing).filter(|(at, _)| starts_with_number(&code[at + spacing.len()..])).count();
    }
    (colours, sizes, code.matches("TableBuilder::new").count())
}

/// Every .rs file under `dir` outside its `tests` folders, theme.rs and tables.rs
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, found);
            }
        } else if name.ends_with(".rs") && name != "theme.rs" && name != "tables.rs" {
            found.push(path);
        }
    }
}

#[test]
fn today_s_tree_keeps_to_its_counts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    sources(&root.join("src"), &mut files);
    files.sort();
    let mut now = vec![];
    for f in &files {
        let (c, s, t) = count(&fs::read_to_string(f).unwrap());
        if c + s + t > 0 {
            now.push((f.strip_prefix(root).unwrap().to_string_lossy().to_string(), c, s, t));
        }
    }
    let kept: Vec<(String, usize, usize, usize)> = KEPT.iter().map(|(f, c, s, t)| (f.to_string(), *c, *s, *t)).collect();
    if now != kept {
        let table: String = now.iter().map(|(f, c, s, t)| format!("    (\"{f}\", {c}, {s}, {t}),\n")).collect();
        panic!("the counts moved (a lower one is written down, a higher one is a new break of the rule); KEPT is now:\nconst KEPT: &[(&str, usize, usize, usize)] = &[\n{table}];");
    }
}

#[test]
fn a_scratch_file_breaks_each_rule() {
    let scratch = "let c = Color32::from_rgb(1, 2, 3);\nui.add_space(4.0);\nlet t = TableBuilder::new(ui);\nlet ok = Color32::TRANSPARENT; // vec2(1.0, 2.0)\n";
    assert_eq!(count(scratch), (1, 1, 1));
}

#[test]
fn every_shared_part_is_in_the_sheet() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let sheet = fs::read_to_string(src.join("partsheet.rs")).unwrap();
    // helpers with nothing of their own to see: the table's own reads and its inset
    const LEFT_OUT: [&str; 14] = [
        "start", "drawn", "record", "fact", "fill", "face_width", "widest_face", "sized", "grid_least", "head_cell", "shown",
        "hovered_row", "jump_to", "inset",
    ];
    let mut missing = vec![];
    for file in ["parts.rs", "controls.rs", "tables.rs"] {
        for line in fs::read_to_string(src.join(file)).unwrap().lines() {
            let Some(rest) = line.strip_prefix("pub fn ") else { continue };
            let name: String = rest.chars().take_while(|&c| is_word(c)).collect();
            let named = sheet.match_indices(&name).any(|(at, _)| {
                !sheet[..at].ends_with(is_word) && !sheet[at + name.len()..].starts_with(is_word)
            });
            if !named && !LEFT_OUT.contains(&name.as_str()) {
                missing.push(format!("{file}: {name}"));
            }
        }
    }
    assert!(missing.is_empty(), "shared parts missing from partsheet.rs: {missing:?}");
}
