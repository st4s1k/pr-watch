use super::LocalPath;

#[test]
fn local_path_matches_local_file_paths_and_not_prose_or_urls() {
    for path in [
        "/private/tmp/x/scratchpad/reply-r1.md",
        "~/notes/reply.md",
        "./reply.md",
        "../reply.md",
        r"C:\Users\a\reply.md",
    ] {
        assert!(LocalPath::of(path), "{path}");
    }
    for text in [
        "Moved the enum to its own file.",
        "see src/a.rs for the change",
        "https://example.org/a/b",
        "",
    ] {
        assert!(!LocalPath::of(text), "{text}");
    }
}
