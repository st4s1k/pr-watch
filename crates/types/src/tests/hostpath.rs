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
