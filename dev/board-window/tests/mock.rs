// prw-dev run mock (cmds/mock.rs): the sheet holds the serve crate's styles, the My tickets parts from LATER too, and a style
// file added to a list reaches it with no change to the command. A made-up dashboard folder; no Chrome.
use prw_dev::cmds::mock::{html, style};
use std::fs;
use std::path::PathBuf;

fn dashboard(name: &str) -> PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("ui")).unwrap();
    fs::write(d.join("index.html"), "<style>\n  /* c */\n  body{x:1}\n/*{{TOKENS_CSS}}*/\n/*{{COMMON_CSS}}*/\n/*{{UI_CSS}}*/\n</style>").unwrap();
    d
}

fn put(dir: &PathBuf, name: &str, css: &str) {
    fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
    fs::write(dir.join(name), css).unwrap();
}

#[test]
fn a_my_tickets_part_has_its_later_styles() {
    let d = dashboard("later");
    put(&d, "ui/answerbox/answerbox.css", ".answerbox-mark{}");
    put(&d, "ui/questions/questions.css", ".questions-mark{}");
    let css = style(&d);
    assert!(css.contains(".answerbox-mark{}") && css.contains(".questions-mark{}"), "{css}");
}

#[test]
fn a_style_file_in_a_list_reaches_the_sheet() {
    let d = dashboard("lists");
    put(&d, "common.css", ".common-mark{}");
    put(&d, "ui/tokens.css", ":root{--tokens-mark:1}");
    put(&d, "ui/button/button.css", ".button-mark{}");
    let css = style(&d);
    for mark in [".common-mark{}", "--tokens-mark:1", ".button-mark{}", "body{x:1}"] {
        assert!(css.contains(mark), "{mark} missing: {css}");
    }
    assert!(!css.contains("/* c */"), "the page's own comments go");
}

#[test]
fn the_page_has_the_theme_and_the_icons() {
    let index = "  spinner: '<svg id=\"s\"/>',\n";
    let page = html("n", "springnight", "a{}", "<i>%SPIN%%CARET%</i>", index);
    assert!(page.contains(r#"data-theme="springnight""#) && page.contains(r#"<svg id="s"/>"#) && !page.contains("%CARET%"), "{page}");
}
