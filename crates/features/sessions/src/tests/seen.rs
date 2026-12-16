use super::*;

#[allow(clippy::disallowed_methods)]
fn folder(name: &str) -> (PathBuf, StateDir) {
    let path = std::env::temp_dir().join(format!("prw-seen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let state_dir = StateDir::new(&path);
    (path, state_dir)
}

#[test]
fn changed_is_false_at_first_true_after_new_bytes_false_after_the_next_record_and_is_per_step() {
    let (path, state_dir) = folder("changed");
    let seen = Seen {
        state_dir: &state_dir,
    };
    let id = json!(1);
    let first = seen.changed(StepKind::Build, &id, b"be brief");
    seen.record(
        StepKind::Build,
        &[Piece {
            id: id.clone(),
            bytes: b"be brief".to_vec(),
        }],
    )
    .unwrap();
    let same = seen.changed(StepKind::Build, &id, b"be brief");
    let after_edit = seen.changed(StepKind::Build, &id, b"be kind");
    let other_step = seen.changed(StepKind::Fix, &id, b"be kind");
    seen.record(
        StepKind::Build,
        &[Piece {
            id: id.clone(),
            bytes: b"be kind".to_vec(),
        }],
    )
    .unwrap();
    let after_start = seen.changed(StepKind::Build, &id, b"be kind");
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(
        (first, same, after_edit, other_step, after_start),
        (false, false, true, false, false)
    );
}

#[test]
fn a_start_that_loads_other_pieces_keeps_what_was_seen_of_the_rest() {
    let (path, state_dir) = folder("kept");
    let seen = Seen {
        state_dir: &state_dir,
    };
    let piece = |id: i64, bytes: &[u8]| Piece {
        id: json!(id),
        bytes: bytes.to_vec(),
    };
    seen.record(StepKind::Build, &[piece(1, b"repo a's own")])
        .unwrap();
    seen.record(StepKind::Build, &[piece(2, b"repo b's own")])
        .unwrap();
    let other_repos_piece = seen.changed(StepKind::Build, &json!(1), b"repo a's own, edited");
    std::fs::remove_dir_all(&path).unwrap();
    assert!(other_repos_piece);
}

#[test]
fn save_writes_atomically_under_lock() {
    let (path, state_dir) = folder("atomic");
    let seen = Seen {
        state_dir: &state_dir,
    };
    for i in 1..=10 {
        seen.record(
            StepKind::Build,
            &[Piece {
                id: json!(i),
                bytes: format!("rule {i}").into_bytes(),
            }],
        )
        .unwrap();
    }
    seen.forget(&json!(3)).unwrap();
    let entries: Vec<String> = std::fs::read_dir(state_dir.join("instructions"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let kept: Value = serde_json::from_str(
        &std::fs::read_to_string(state_dir.join("instructions/seen.json")).unwrap(),
    )
    .unwrap();
    std::fs::remove_dir_all(&path).unwrap();
    assert!(
        !entries.iter().any(|name| name.contains(".tmp.")),
        "{entries:?}"
    );
    assert!(kept["build"]["3"].is_null());
    assert!(kept["build"]["10"].is_string());
}
