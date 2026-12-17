use prw_core::support::SupportBundle;
use std::path::Path;

#[test]
fn support_bundle_saved_line_names_contents_and_read_first() {
    for shown in [true, false] {
        let line = SupportBundle::saved_line("pr-watch-support-2026.zip", shown);
        assert!(line.contains("the logs"), "{line}");
        assert!(line.contains("the errors"), "{line}");
        assert!(line.contains("the settings"), "{line}");
        assert!(line.contains(SupportBundle::NOTE), "{line}");
        assert!(!line.contains("attach it"), "{line}");
        assert_eq!(line.contains(", shown"), shown, "{line}");
    }
}

#[test]
fn support_bundle_docs_match_app_note() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for rel in ["docs/using/logs/README.md", "docs/using/errors/README.md"] {
        let text = std::fs::read_to_string(root.join(rel)).unwrap();
        assert!(
            text.contains(SupportBundle::NOTE),
            "{rel} is missing SupportBundle::NOTE"
        );
    }
}
