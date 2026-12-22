use prw_dev::cmds::sonarscan::{failure_lines, flags, json_from, scan, Cleanup, Flags};
use prw_dev::node::Node;
use std::fmt::Write as _;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn the_flags_are_read_and_the_project_defaults_to_pr_watch() {
    assert_eq!(
        flags(&[]),
        Flags {
            project: "pr-watch".into(),
            ..Flags::default()
        }
    );
    let f = flags(&words(&[
        "--quiet",
        "--project",
        "k",
        "--dir",
        "/d",
        "--only",
        "a.ts,b.ts",
    ]));
    assert_eq!(
        (f.quiet, f.project.as_str(), f.dir.as_deref(), f.only),
        (true, "k", Some("/d"), words(&["a.ts", "b.ts"]))
    );
}

#[test]
fn the_cli_answer_is_read_from_its_first_brace() {
    let v = json_from("logged in as x\n{\"token\":\"abc\"} trailing").unwrap();
    assert_eq!(v["token"], "abc");
    assert!(json_from("no json").is_none());
}

#[test]
fn a_failed_scan_prints_its_first_error_and_the_last_five_else_the_last_twenty() {
    let with_error = "a\nERROR first\nc\nd\ne\nf\ng\nh";
    assert_eq!(
        failure_lines(with_error),
        words(&["ERROR first", "d", "e", "f", "g", "h"])
    );
    let long: String = (1..=30).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "line {n}");
        out
    });
    let tail = failure_lines(&long);
    assert_eq!(
        (tail.len(), tail[0].as_str(), tail[19].as_str()),
        (20, "line 11", "line 30")
    );
}

#[test]
fn scan_runs_npx_beside_canonical_node_when_node_is_a_link() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let root = std::env::temp_dir().join(format!("prw-scan-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let real_bin = root.join("real/bin");
    let link_bin = root.join("link/bin");
    let copy = root.join("copy");
    let log = root.join("scan.log");
    let marker = root.join("ran");
    std::fs::create_dir_all(&real_bin).unwrap();
    std::fs::create_dir_all(&link_bin).unwrap();
    std::fs::create_dir_all(&copy).unwrap();

    let real_node = real_bin.join("node");
    std::fs::write(&real_node, "#!/bin/sh\necho strip\n").unwrap();
    std::fs::set_permissions(&real_node, std::fs::Permissions::from_mode(0o755)).unwrap();

    let real_npx = real_bin.join("npx");
    std::fs::write(
        &real_npx,
        format!("#!/bin/sh\n: > \"{}\"\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&real_npx, std::fs::Permissions::from_mode(0o755)).unwrap();

    let link_node = link_bin.join("node");
    symlink(&real_node, &link_node).unwrap();

    let prev = std::env::var_os("PATH");
    unsafe { std::env::set_var("PATH", &link_bin) };
    let node = Node::find().unwrap();
    let mut guard = Cleanup {
        sonar: root.join("no-sonar"),
        name: "test".into(),
        copy: copy.clone(),
        log: log.clone(),
        scan: None,
    };
    let ran = scan(&copy, &log, &node, "pr-watch", "tok", &mut guard);
    match prev {
        Some(v) => unsafe { std::env::set_var("PATH", v) },
        None => unsafe { std::env::remove_var("PATH") },
    }

    let ok = marker.is_file();
    drop(guard);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(ran.unwrap(), Some(true));
    assert!(ok);
}

#[test]
fn scan_reports_folder_when_npx_is_missing_beside_node() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("prw-scan-nonpx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let real_bin = root.join("real/bin");
    let copy = root.join("copy");
    let log = root.join("scan.log");
    std::fs::create_dir_all(&real_bin).unwrap();
    std::fs::create_dir_all(&copy).unwrap();

    let real_node = real_bin.join("node");
    std::fs::write(&real_node, "#!/bin/sh\necho strip\n").unwrap();
    std::fs::set_permissions(&real_node, std::fs::Permissions::from_mode(0o755)).unwrap();

    let prev = std::env::var_os("PATH");
    unsafe { std::env::set_var("PATH", &real_bin) };
    let mut guard = Cleanup {
        sonar: root.join("no-sonar"),
        name: "test".into(),
        copy: copy.clone(),
        log: log.clone(),
        scan: None,
    };
    let err = scan(&copy, &log, &real_node, "pr-watch", "tok", &mut guard).unwrap_err();
    match prev {
        Some(v) => unsafe { std::env::set_var("PATH", v) },
        None => unsafe { std::env::remove_var("PATH") },
    }

    drop(guard);
    let _ = std::fs::remove_dir_all(&root);
    let text = err.to_string();
    assert!(
        text.contains("no npx in") && text.contains(&real_bin.display().to_string()),
        "got: {text}"
    );
}
