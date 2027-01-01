use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const KEPT: &[(&str, usize, usize, usize)] = &[
    ("crates/ui/src/controls.rs", 0, 1, 0),
    ("crates/ui/src/parts.rs", 0, 2, 0),
    ("crates/ui/src/usage.rs", 0, 4, 0),
    ("crates/ui/src/weekchart.rs", 0, 2, 0),
    ("crates/ui/src/widgets.rs", 0, 8, 0),
    ("crates/window/src/notices.rs", 0, 1, 0),
    ("crates/window/src/sidebar.rs", 0, 3, 0),
];

const SIZED: [&str; 25] = [
    "add_space",
    "vec2",
    "splat",
    "symmetric",
    "same",
    "image",
    "spinner",
    "desired_height",
    "desired_width",
    "min_col_width",
    "set_min_width",
    "set_min_height",
    "at_least",
    "at_most",
    "initial",
    "exact",
    "monospace",
    "proportional",
    "regular",
    "semibold",
    "corner_radius",
    "shrink",
    "expand",
    "shrink2",
    "expand2",
];

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn starts_with_number(rest: &str) -> bool {
    let rest = rest.trim_start().trim_start_matches('-');
    rest.starts_with(|c: char| c.is_ascii_digit())
}

fn count(text: &str) -> (usize, usize, usize) {
    let code: String = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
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
                continue;
            }
            let args = &code[at + name.len() + 1..];
            let args = args.trim_start();
            let args = args.strip_prefix("ui,").unwrap_or(args);
            sizes += usize::from(starts_with_number(args));
        }
    }
    for spacing in ["item_spacing = ", "item_spacing.x = ", "item_spacing.y = "] {
        sizes += code
            .match_indices(spacing)
            .filter(|(at, _)| starts_with_number(&code[at + spacing.len()..]))
            .count();
    }
    (colours, sizes, code.matches("TableBuilder::new").count())
}

fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

fn sources(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "tests" {
                sources(root, &path, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && name != "tables.rs"
            && rel_path(root, &path) != "crates/ui/src/theme.rs"
            && rel_path(root, &path) != "crates/ui/src/themes.rs"
        {
            found.push(path);
        }
    }
}

#[test]
fn today_s_tree_keeps_to_its_counts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    for part in ["crates/ui/src", "crates/window/src"] {
        sources(&root, &root.join(part), &mut files);
    }
    let mut now = vec![];
    for f in &files {
        let (c, s, t) = count(&fs::read_to_string(f).unwrap());
        if c + s + t > 0 {
            now.push((rel_path(&root, f), c, s, t));
        }
    }
    now.sort_by(|a, b| a.0.cmp(&b.0));
    let kept: Vec<(String, usize, usize, usize)> = KEPT
        .iter()
        .map(|(f, c, s, t)| (f.to_string(), *c, *s, *t))
        .collect();
    if now != kept {
        let table: String = now.iter().fold(String::new(), |mut out, (f, c, s, t)| {
            let _ = writeln!(out, "    (\"{f}\", {c}, {s}, {t}),");
            out
        });
        panic!("the counts moved (a lower one is written down, a higher one is a new break of the rule); KEPT is now:\nconst KEPT: &[(&str, usize, usize, usize)] = &[\n{table}];");
    }
}

#[test]
fn a_scratch_file_breaks_each_rule() {
    let scratch = "let c = Color32::from_rgb(1, 2, 3);\nui.add_space(4.0);\nlet t = TableBuilder::new(ui);\nlet ok = Color32::TRANSPARENT; // vec2(1.0, 2.0)\n";
    assert_eq!(count(scratch), (1, 1, 1));
}

#[test]
fn windows_backslashes_normalize_to_forward_slashes() {
    assert_eq!(
        rel_path(Path::new("repo"), Path::new(r"repo/crates\ui\src\theme.rs")),
        "crates/ui/src/theme.rs"
    );
}

#[test]
fn architecture_doc_matches_kept_totals() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let doc = fs::read_to_string(root.join("docs/development/architecture.md")).unwrap();
    let (colours, sizes, tables) = KEPT.iter().fold((0, 0, 0), |(c, s, t), &(_, dc, ds, dt)| {
        (c + dc, s + ds, t + dt)
    });
    for want in [
        format!("{colours} raw colours"),
        format!("{sizes} raw sizes"),
        format!("{tables} hand-built tables"),
    ] {
        assert!(
            doc.contains(&want),
            "docs/development/architecture.md does not match KEPT total `{want}`"
        );
    }
}

fn board_sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "tests" {
                board_sources(&path, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn singleline_hits(root: &Path, dirs: &[&str]) -> Vec<String> {
    let mut files = vec![];
    for dir in dirs {
        board_sources(&root.join(dir), &mut files);
    }
    let mut hits = vec![];
    for file in files {
        let rel = rel_path(root, &file);
        if rel == "crates/ui/src/controls.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        if text.contains("TextEdit::singleline") {
            hits.push(rel);
        }
    }
    hits
}

#[test]
fn no_raw_singleline_text_edit_outside_controls() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hits = singleline_hits(&root, &["crates/ui/src", "crates/window/src"]);
    assert!(
        hits.is_empty(),
        "use prw_ui::controls::field instead of TextEdit::singleline:\n{}",
        hits.join("\n")
    );
}

#[test]
fn singleline_guard_catches_a_scratch_file() {
    let dir = std::env::temp_dir().join(format!("prw-singleline-guard-{}", std::process::id()));
    let src = dir.join("crates/window/src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("sample.rs"), "let _ = TextEdit::singleline(s);").unwrap();
    let found = singleline_hits(&dir, &["crates/window/src"]);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(found, vec!["crates/window/src/sample.rs"]);
}

#[test]
fn window_builds_no_raw_button() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    board_sources(&root.join("crates/window/src"), &mut files);
    let mut hits = vec![];
    for file in files {
        let rel = rel_path(&root, &file);
        let text = fs::read_to_string(&file).unwrap();
        let checked = if rel == "crates/window/src/macbar.rs" {
            text.replace("status_item.button(", "")
        } else {
            text
        };
        for needle in [
            ".button(",
            ".small_button(",
            "controls::button(",
            "egui::Button::new",
            "\"\\u{d7}\"",
            "\"\u{d7}\"",
            "button(\"OK\"",
            "button(ui, \"OK\"",
            "link(ui, \"OK\"",
        ] {
            if checked.contains(needle) {
                hits.push(format!("{rel}: {needle}"));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "crates/window/src must use prw-ui buttons:\n{}",
        hits.join("\n")
    );
}

#[test]
fn a_heavier_word_names_the_semibold_font() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    for dir in ["crates/ui/src", "crates/window/src"] {
        board_sources(&root.join(dir), &mut files);
    }
    let hits: Vec<String> = files
        .iter()
        .filter(|file| fs::read_to_string(file).unwrap().contains(".strong()"))
        .map(|file| rel_path(&root, file))
        .collect();
    assert!(
        hits.is_empty(),
        ".strong() only picks a colour, and .color() overrules it: use .font(theme::semibold(size)):\n{}",
        hits.join("\n")
    );
}

#[test]
fn dialogs_are_built_in_one_place() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    for dir in ["crates/ui/src", "crates/window/src"] {
        board_sources(&root.join(dir), &mut files);
    }
    let found: Vec<String> = files
        .iter()
        .filter(|file| fs::read_to_string(file).unwrap().contains("Modal::new("))
        .map(|file| rel_path(&root, file))
        .collect();
    assert_eq!(
        found,
        ["crates/ui/src/dialog.rs"],
        "open a dialog with prw_ui::dialog::Dialog, so it gets the dialog frame"
    );
}

#[test]
fn no_direct_with_context_setup_outside_kit_harness() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    board_sources(&root.join("crates"), &mut files);
    let mut hits = vec![];
    for file in files {
        let rel = rel_path(&root, &file);
        if rel == "crates/ui/src/kit_harness.rs" || rel == "crates/codeguard/tests/rules.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        if text.contains("with_context_setup") {
            hits.push(rel);
        }
    }
    assert!(
        hits.is_empty(),
        "use prw_ui::kit_harness::builder instead of with_context_setup:\n{}",
        hits.join("\n")
    );
}

#[test]
fn the_code_rules_run_in_this_test_program() {
    let all =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/all.rs")).unwrap();
    assert!(
        all.lines().any(|line| line == "mod code;"),
        "crates/codeguard/tests/all.rs is missing `mod code;`: no code rule would run"
    );
}

fn scroll_style_files(dir: &Path, root: &Path, found: &mut Vec<String>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if path.is_dir() {
            if e.file_name() != "tests" && e.file_name() != "target" {
                scroll_style_files(&path, root, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && fs::read_to_string(&path).unwrap().contains("ScrollStyle")
        {
            found.push(rel_path(root, &path));
        }
    }
}

#[test]
fn one_scroll_style_is_built_in_the_theme_alone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = vec![];
    scroll_style_files(&root.join("crates"), &root, &mut found);
    assert_eq!(found, ["crates/ui/src/theme.rs"]);
}

fn has_numeric_literal(args: &str) -> bool {
    let bytes = args.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_digit() {
            let prev = i.checked_sub(1).map(|p| bytes[p]);
            let part_of_ident = prev.is_some_and(|p| p.is_ascii_alphanumeric() || p == b'_');
            if !part_of_ident {
                return true;
            }
        }
    }
    false
}

fn call_args(rest: &str) -> &str {
    let mut depth = 1usize;
    for (i, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[..i];
                }
            }
            _ => {}
        }
    }
    rest
}

fn margin_literal_hits(root: &Path, dirs: &[&str]) -> Vec<String> {
    let mut files = vec![];
    for dir in dirs {
        board_sources(&root.join(dir), &mut files);
    }
    let mut hits = vec![];
    for file in files {
        let rel = rel_path(root, &file);
        if rel == "crates/ui/src/theme.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        let code: String = text
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        for call in ["Margin::symmetric(", "Margin::same("] {
            for (at, _) in code.match_indices(call) {
                let args = call_args(&code[at + call.len()..]);
                if has_numeric_literal(args) {
                    let line = code[..at].lines().count().max(1);
                    hits.push(format!("{rel}:{line}: {call}{args})"));
                }
            }
        }
    }
    hits.sort();
    hits
}

#[test]
fn no_raw_margin_literals_outside_theme() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hits = margin_literal_hits(&root, &["crates/ui/src", "crates/window/src"]);
    assert!(
        hits.is_empty(),
        "use prw_ui::theme spacing tokens instead of raw Margin literals:\n{}",
        hits.join("\n")
    );
}

#[test]
fn margin_literal_guard_catches_scratch_file() {
    let dir = std::env::temp_dir().join(format!("prw-margin-guard-{}", std::process::id()));
    let src = dir.join("crates/window/src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("sample.rs"),
        "let a = Margin::symmetric(4, 2);\n\
         let b = Margin::same(6);\n\
         let ok = Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN);\n",
    )
    .unwrap();
    let found = margin_literal_hits(&dir, &["crates/window/src"]);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(found.len(), 2, "expected 2 raw margin hits, got {found:?}");
    assert!(found
        .iter()
        .any(|hit| hit.contains("Margin::symmetric(4, 2)")));
    assert!(found.iter().any(|hit| hit.contains("Margin::same(6)")));
}

fn hover_text_hits(root: &Path, dirs: &[&str]) -> Vec<String> {
    let mut files = vec![];
    for dir in dirs {
        board_sources(&root.join(dir), &mut files);
    }
    let mut hits = vec![];
    for file in files {
        let rel = rel_path(root, &file);
        if rel == "crates/ui/src/widgets.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        for (idx, raw) in text.lines().enumerate() {
            let line = raw.split("//").next().unwrap_or("");
            for needle in [".on_hover_text(", ".on_disabled_hover_text("] {
                if line.contains(needle) {
                    hits.push(format!("{rel}:{}: {needle}", idx + 1));
                }
            }
        }
    }
    hits.sort();
    hits
}

#[test]
fn no_raw_hover_text_outside_widgets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hits = hover_text_hits(&root, &["crates/ui/src", "crates/window/src"]);
    assert!(
        hits.is_empty(),
        "use prw_ui::widgets::tooltip or disabled_tooltip instead of raw hover text:\n{}",
        hits.join("\n")
    );
}

#[test]
fn hover_text_guard_catches_scratch_file() {
    let dir = std::env::temp_dir().join(format!("prw-hover-guard-{}", std::process::id()));
    let ui_src = dir.join("crates/ui/src");
    let win_src = dir.join("crates/window/src");
    fs::create_dir_all(&ui_src).unwrap();
    fs::create_dir_all(&win_src).unwrap();
    fs::write(
        ui_src.join("widgets.rs"),
        "let _ = r.on_hover_text(\"ok\");\nlet _ = r.on_disabled_hover_text(\"ok\");\n",
    )
    .unwrap();
    fs::write(
        win_src.join("sample.rs"),
        "let _ = a.on_hover_text(\"one\");\nlet _ = b.on_disabled_hover_text(\"two\");\n",
    )
    .unwrap();
    let found = hover_text_hits(&dir, &["crates/ui/src", "crates/window/src"]);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        found,
        vec![
            "crates/window/src/sample.rs:1: .on_hover_text(",
            "crates/window/src/sample.rs:2: .on_disabled_hover_text(",
        ]
    );
}

const KEPT_HOVER_UI: &[(&str, usize)] = &[
    ("crates/ui/src/loadmeter.rs", 1),
    ("crates/window/src/rulesection.rs", 2),
];

fn hover_ui_counts(root: &Path, dirs: &[&str]) -> Vec<(String, usize)> {
    let mut files = vec![];
    for dir in dirs {
        board_sources(&root.join(dir), &mut files);
    }
    let mut counts = vec![];
    for file in files {
        let rel = rel_path(root, &file);
        let text = fs::read_to_string(&file).unwrap();
        let n = text
            .lines()
            .filter(|raw| {
                let line = raw.split("//").next().unwrap_or("");
                line.contains(".on_hover_ui(")
            })
            .count();
        if n > 0 {
            counts.push((rel, n));
        }
    }
    counts.sort_by(|a, b| a.0.cmp(&b.0));
    counts
}

#[test]
fn no_raw_hover_ui_outside_allowed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let now = hover_ui_counts(&root, &["crates/ui/src", "crates/window/src"]);
    let kept: Vec<(String, usize)> = KEPT_HOVER_UI
        .iter()
        .map(|(f, n)| (f.to_string(), *n))
        .collect();
    assert_eq!(
        now, kept,
        "use prw_ui::widgets::tooltip instead of raw .on_hover_ui("
    );
}

#[test]
fn hover_ui_guard_catches_scratch_file() {
    let dir = std::env::temp_dir().join(format!("prw-hover-ui-guard-{}", std::process::id()));
    let win_src = dir.join("crates/window/src");
    fs::create_dir_all(&win_src).unwrap();
    fs::write(
        win_src.join("sample.rs"),
        "let _ = r.on_hover_ui(|ui| { ui.label(\"x\"); });\n",
    )
    .unwrap();
    let found = hover_ui_counts(&dir, &["crates/window/src"]);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(found, vec![("crates/window/src/sample.rs".to_string(), 1)]);
}

const PROCESS_KILL_SYMBOLS: [&str; 13] = [
    "kill_process_group",
    "kill_process",
    "test_kill_process",
    "killpg",
    "libc::kill",
    "taskkill",
    "ProcessGroup::force",
    "ProcessGroup::term",
    "ProcessGroup::stop",
    "ProcessGroup(",
    "end_hosts_for_state",
    "end_hosts_of",
    "kill_tree",
];

fn non_test_crate_sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "tests" && name != "target" {
                non_test_crate_sources(&path, found);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") && name != "tests.rs" {
            found.push(path);
        }
    }
}

fn contains_symbol(line: &str, symbol: &str) -> bool {
    let ends_with_word = symbol.chars().next_back().is_some_and(is_word);
    for (at, _) in line.match_indices(symbol) {
        let before = line[..at].chars().next_back();
        let after = line[at + symbol.len()..].chars().next();
        let before_ok = !before.is_some_and(is_word);
        let after_ok = !ends_with_word || !after.is_some_and(is_word);
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

fn is_use_line(trimmed: &str) -> bool {
    trimmed.starts_with("use ")
        || trimmed.starts_with("pub use ")
        || trimmed
            .strip_prefix("pub(")
            .and_then(|rest| rest.split_once(')'))
            .is_some_and(|(_, after)| after.trim_start().starts_with("use "))
}

fn file_calls_process_kill(text: &str) -> bool {
    let mut in_use = false;
    let mut mentions_process_group = false;
    let mut calls_dot_kill = false;
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("");
        let trimmed = line.trim_start();
        if in_use || is_use_line(trimmed) {
            in_use = !trimmed.contains(';');
            continue;
        }
        if PROCESS_KILL_SYMBOLS
            .iter()
            .any(|sym| contains_symbol(line, sym))
        {
            return true;
        }
        if contains_symbol(line, "ProcessGroup") {
            mentions_process_group = true;
        }
        if line.contains(".kill()") {
            calls_dot_kill = true;
        }
        if mentions_process_group && calls_dot_kill {
            return true;
        }
    }
    false
}

fn mutants_exclude_globs(root: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(root.join(".cargo/mutants.toml")) else {
        return vec![];
    };
    let mut in_array = false;
    let mut globs = vec![];
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let rest = if in_array {
            line
        } else if let Some(after_key) = line.strip_prefix("exclude_globs") {
            let after_key = after_key.trim_start();
            let Some(after_eq) = after_key.strip_prefix('=') else {
                continue;
            };
            let Some(after_open) = after_eq.trim_start().strip_prefix('[') else {
                continue;
            };
            in_array = true;
            after_open
        } else {
            continue;
        };
        let (segment, closed) = match rest.split_once(']') {
            Some((before, _)) => (before, true),
            None => (rest, false),
        };
        let mut chars = segment.chars();
        while let Some(ch) = chars.next() {
            if ch == '"' || ch == '\'' {
                let mut item = String::new();
                for inner in chars.by_ref() {
                    if inner == ch {
                        break;
                    }
                    item.push(inner);
                }
                if !item.is_empty() {
                    globs.push(item.replace('\\', "/"));
                }
            }
        }
        if closed {
            break;
        }
    }
    globs
}

fn unexcluded_process_kill_files(root: &Path) -> Vec<String> {
    let excluded = mutants_exclude_globs(root);
    let mut files = vec![];
    let crates_dir = root.join("crates");
    if crates_dir.is_dir() {
        non_test_crate_sources(&crates_dir, &mut files);
    }
    let mut hits = vec![];
    for file in files {
        let rel = rel_path(root, &file);
        if excluded.iter().any(|entry| entry == &rel) {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        if file_calls_process_kill(&text) {
            hits.push(rel);
        }
    }
    hits.sort();
    hits
}

#[test]
fn process_kill_files_are_excluded_from_cargo_mutants() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hits = unexcluded_process_kill_files(&root);
    assert!(
        hits.is_empty(),
        "list every non-test file calling OS process-signaling syscalls or process-kill helpers in .cargo/mutants.toml exclude_globs:\n{}",
        hits.join("\n")
    );
}

#[test]
fn process_kill_guard_catches_scratch_file() {
    let dir = std::env::temp_dir().join(format!("prw-process-kill-guard-{}", std::process::id()));
    let cargo_dir = dir.join(".cargo");
    let src = dir.join("crates/demo/src");
    let tests_dir = dir.join("crates/demo/tests");
    fs::create_dir_all(&cargo_dir).unwrap();
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&tests_dir).unwrap();
    fs::write(
        cargo_dir.join("mutants.toml"),
        "exclude_globs = [\n    \"crates/demo/src/excluded.rs\",\n]\n",
    )
    .unwrap();
    fs::write(
        src.join("excluded.rs"),
        "let _ = kill_process_group(pid, sig);\n",
    )
    .unwrap();
    fs::write(
        src.join("comment_only.rs"),
        "// kill_process_group(pid, sig);\n// ProcessGroup::force(pid);\nlet _ = 1;\n",
    )
    .unwrap();
    fs::write(
        src.join("lib.rs"),
        "use testprograms::{end_hosts_for_state, end_hosts_of, ProcessGroup};\npub use testprograms::{ProcessGroup as Pg, end_hosts_for_state as end};\n",
    )
    .unwrap();
    fs::write(src.join("unexcluded.rs"), "let _ = libc::kill(pid, 9);\n").unwrap();
    fs::write(
        src.join("pg_force.rs"),
        "fn f(pid: u32) { ProcessGroup::force(pid); }\n",
    )
    .unwrap();
    fs::write(
        src.join("pg_term.rs"),
        "fn f(pid: u32) { ProcessGroup::term(pid); }\n",
    )
    .unwrap();
    fs::write(
        src.join("pg_stop.rs"),
        "fn f(pid: u32) { ProcessGroup::stop(pid, None, || {}); }\n",
    )
    .unwrap();
    fs::write(
        src.join("pg_ctor.rs"),
        "fn f(pid: u32) { ProcessGroup(pid).kill(); }\n",
    )
    .unwrap();
    fs::write(
        src.join("pg_binding.rs"),
        "fn f(pg: ProcessGroup) { pg.kill(); }\n",
    )
    .unwrap();
    fs::write(
        src.join("end_state.rs"),
        "fn f() { end_hosts_for_state(p, r); }\n",
    )
    .unwrap();
    fs::write(src.join("end_of.rs"), "fn f() { end_hosts_of(d, r); }\n").unwrap();
    fs::write(src.join("kill_tree.rs"), "fn f() { kill_tree(pid, r); }\n").unwrap();
    fs::write(src.join("tests.rs"), "let _ = kill_process(pid, sig);\n").unwrap();
    fs::write(tests_dir.join("it.rs"), "Command::new(\"taskkill\");\n").unwrap();
    let found = unexcluded_process_kill_files(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        found,
        vec![
            "crates/demo/src/end_of.rs",
            "crates/demo/src/end_state.rs",
            "crates/demo/src/kill_tree.rs",
            "crates/demo/src/pg_binding.rs",
            "crates/demo/src/pg_ctor.rs",
            "crates/demo/src/pg_force.rs",
            "crates/demo/src/pg_stop.rs",
            "crates/demo/src/pg_term.rs",
            "crates/demo/src/unexcluded.rs",
        ]
    );
}
