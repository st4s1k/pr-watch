use std::path::Path;

use crate::hostpath::HostPath;
use crate::System;

#[test]
fn name_and_last_parts_handle_windows_and_unix_paths() {
    assert_eq!(
        HostPath::name(System::Windows, r"C:\a\platform"),
        "platform"
    );
    assert_eq!(
        HostPath::name(System::Windows, "C:/a/platform/"),
        "platform"
    );
    assert_eq!(HostPath::name(System::Mac, "/a/platform/"), "platform");
    assert_eq!(
        HostPath::last(System::Windows, r"C:\a\platform", 2),
        "a/platform"
    );
    assert_eq!(
        HostPath::last(System::Windows, "C:/a/platform/", 2),
        "a/platform"
    );
    assert_eq!(
        HostPath::last(System::Linux, "/a/platform/", 2),
        "a/platform"
    );
    assert_eq!(HostPath::trim_end(System::Windows, r"C:\"), r"C:\");
    assert_eq!(HostPath::trim_end(System::Mac, "///"), "/");
}

#[test]
fn is_whole_checks_drive_share_home_and_unix_roots() {
    for path in [r"C:\a", "C:/a", r"\\s\share\a", "~/a", r"~\a"] {
        assert!(HostPath::is_whole(System::Windows, path), "{path}");
    }
    for path in ["C:a", r"a\b", "/a", ""] {
        assert!(!HostPath::is_whole(System::Windows, path), "{path}");
    }
    for path in ["/a", "~/a"] {
        assert!(HostPath::is_whole(System::Mac, path), "{path}");
        assert!(HostPath::is_whole(System::Linux, path), "{path}");
    }
    for path in [r"C:\a", r"~\a", "a/b"] {
        assert!(!HostPath::is_whole(System::Mac, path), "{path}");
    }
}

#[test]
fn file_uri_round_trips_drive_share_unix_and_home() {
    let cases = [
        (System::Windows, r"C:\a\b", "file:///C:/a/b"),
        (
            System::Windows,
            r"\\server\share\a",
            "file://server/share/a",
        ),
        (System::Mac, "/a/b", "file:///a/b"),
        (System::Linux, "/a/b", "file:///a/b"),
    ];
    for (system, path, uri) in cases {
        assert_eq!(HostPath::to_file_uri(system, path), uri);
        assert_eq!(HostPath::from_file_uri(system, uri).as_deref(), Some(path));
    }
    assert_eq!(
        HostPath::to_file_uri(System::Windows, "/chats/ab12/shot.png"),
        "file:///chats/ab12/shot.png"
    );
    assert_eq!(
        HostPath::from_file_uri(System::Mac, "file://~/Team%20Notes.md").as_deref(),
        Some("~/Team%20Notes.md")
    );
    assert_eq!(
        HostPath::from_file_uri(System::Windows, "file://~/Team%20Notes.md").as_deref(),
        Some("~/Team%20Notes.md")
    );
}

#[test]
fn file_uri_matches_scheme_ascii_case_insensitively() {
    assert_eq!(
        HostPath::from_file_uri(System::Mac, "FILE:///Applications/Test.app").as_deref(),
        Some("/Applications/Test.app")
    );
    assert_eq!(
        HostPath::from_file_uri(System::Linux, "File:///tmp/report.md").as_deref(),
        Some("/tmp/report.md")
    );
    assert_eq!(
        HostPath::from_file_uri(System::Windows, "FILE:///C:/a/b").as_deref(),
        Some(r"C:\a\b")
    );
    assert_eq!(
        HostPath::from_file_uri(System::Mac, "FiLe://~/Team%20Notes.md").as_deref(),
        Some("~/Team%20Notes.md")
    );
    for other in [
        "https://example.com",
        "smb://host/share",
        "applescript://com.apple.scripteditor",
        "file:/Applications/Test.app",
    ] {
        assert_eq!(HostPath::from_file_uri(System::Mac, other), None, "{other}");
    }
}

#[test]
fn from_local_file_uri_accepts_windows_drive_uris_and_blocks_shares() {
    for (uri, want) in [
        (r"file://C:\work\plan.md", r"C:\work\plan.md"),
        ("file://C:/work/plan.md", r"C:\work\plan.md"),
        (r"FILE://C:\work\plan.md", r"C:\work\plan.md"),
        ("file:///C:/work/plan.md", r"C:\work\plan.md"),
        ("file://localhost/C:/work/plan.md", r"C:\work\plan.md"),
    ] {
        assert_eq!(
            HostPath::from_local_file_uri(System::Windows, uri).as_deref(),
            Some(want),
            "{uri}"
        );
    }
    for blocked in [
        "file://attacker.example/share/note.md",
        "file:////attacker.example/share/note.md",
        "file://localhost//attacker.example/share/note.md",
        "file://c:relative.md",
    ] {
        assert_eq!(
            HostPath::from_local_file_uri(System::Windows, blocked),
            None,
            "{blocked}"
        );
    }
    assert_eq!(
        HostPath::from_local_file_uri(System::Mac, r"file://C:\work\plan.md"),
        None
    );
}

#[test]
fn windows_path_comparison_ignores_ascii_case_and_slash_direction() {
    assert!(HostPath::is_under_for(
        System::Windows,
        Path::new(r"C:\Users\Dev\Work\a.rs"),
        Path::new("c:/users/dev")
    ));
    assert!(HostPath::same_for(
        System::Windows,
        Path::new(r"\\?\C:\Users\Dev"),
        Path::new("c:/users/dev/")
    ));
    assert_eq!(
        HostPath::strip_prefix_text(System::Windows, r"C:\Users\Dev\Work\a.rs", "c:/users/dev"),
        Some(vec!["Work".to_string(), "a.rs".to_string()])
    );
    assert!(!HostPath::is_under_for(
        System::Linux,
        Path::new("/Users/Dev/a.rs"),
        Path::new("/users/dev")
    ));
}

#[cfg(windows)]
#[test]
fn windows_canonical_strips_verbatim_and_matches_short_names_and_case() {
    let dir = std::env::temp_dir().join(format!("prw-hostpath-{}", std::process::id()));
    let sub = dir.join("LongFolderName");
    std::fs::create_dir_all(&sub).unwrap();
    let canon = HostPath::canonical(&sub).unwrap();
    let canon_text = canon.to_string_lossy();
    assert!(!canon_text.starts_with(r"\\?\"), "{canon_text}");
    assert!(HostPath::is_under_for(
        System::Windows,
        Path::new(r"C:\A\b"),
        Path::new(r"c:\a")
    ));
    let upper = Path::new(&canon_text.to_ascii_uppercase()).to_path_buf();
    assert!(HostPath::same(&canon, &upper));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn expand_home_joins_a_tilde_path_onto_home_and_leaves_the_rest() {
    let home = Path::new("/h");
    let joined = |rest: &str| Some(home.join(rest));
    for system in [System::Mac, System::Linux, System::Windows] {
        let windows = system == System::Windows;
        let cases = [
            ("~", Some(home.to_path_buf())),
            ("~/a/b", joined("a/b")),
            (r"~\a\b", if windows { joined(r"a\b") } else { None }),
            ("/abs", None),
            (r"C:\x", None),
            ("~user/x", None),
            ("~~/x", None),
            ("", None),
        ];
        for (text, want) in cases {
            let want = want.unwrap_or_else(|| Path::new(text).to_path_buf());
            assert_eq!(
                HostPath::expand_home(system, text, Some(home)),
                want,
                "{system:?} {text:?}"
            );
        }
        for text in ["~", "~/a/b", r"~\a\b", "/abs", ""] {
            assert_eq!(
                HostPath::expand_home(system, text, None),
                Path::new(text),
                "{system:?} {text:?} with no home"
            );
        }
    }
}

#[test]
fn a_folder_that_is_or_holds_the_home_folder_is_told_from_one_inside_it() {
    let above = crate::fresh_dir("prw-hostpath-holds-home");
    let home = above.join("home");
    std::fs::create_dir_all(home.join("x")).unwrap();
    std::env::set_var("HOME", &home);

    for wide in [
        Path::new(""),
        Path::new("/"),
        &above,
        &home,
        &home.join("x").join(".."),
    ] {
        assert!(HostPath::holds_home(wide), "{}", wide.display());
    }
    for inside in [home.join("x"), home.join("not-there")] {
        assert!(!HostPath::holds_home(&inside), "{}", inside.display());
    }
    let _ = std::fs::remove_dir_all(&above);
}
