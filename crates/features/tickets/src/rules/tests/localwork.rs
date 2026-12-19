use super::*;

#[test]
fn parse_parts_rejects_missing_empty_or_bad_result() {
    assert!(matches!(
        LocalWorkRule::parse_parts(&json!({})),
        Err(LocalWorkError::NoList)
    ));
    assert!(matches!(
        LocalWorkRule::parse_parts(&json!({"parts": []})),
        Err(LocalWorkError::Empty)
    ));
    assert!(matches!(
        LocalWorkRule::parse_parts(&json!({"parts": [{"part": "sign in", "result": "maybe"}]})),
        Err(LocalWorkError::BadResult { .. })
    ));
}

#[test]
fn passed_failed_and_yours_select_matching_parts() {
    let parsed = LocalWorkRule::parse_parts(&json!({
        "parts": [
            {"part": "sign in", "result": "pass", "why": "ok"},
            {"part": "claims", "result": "fail", "why": "broken"},
            {"part": "deploy", "result": "yours", "why": "manual"}
        ]
    }))
    .unwrap();
    assert_eq!(LocalWorkRule::passed(&parsed), ["sign in"]);
    assert_eq!(
        LocalWorkRule::failed(&parsed).map(|p| p.what.as_str()),
        Some("claims")
    );
    assert_eq!(LocalWorkRule::yours(&parsed).as_deref(), Some("deploy"));
}

#[test]
fn shows_failed_checks_local_and_over_steps() {
    assert!(LocalWorkRule::shows_failed(Some("local")));
    assert!(LocalWorkRule::shows_failed(Some("over")));
    assert!(!LocalWorkRule::shows_failed(Some("pr")));
}

#[test]
fn note_blocks_on_started_or_matching_skill_state() {
    assert_eq!(LocalWorkRule::note_blocks(None, "s1"), NoteBlock::Allow);
    assert_eq!(
        LocalWorkRule::note_blocks(Some("started"), "s1"),
        NoteBlock::Block
    );
    let note = LocalWorkRule::missing_skill_note("prw:prw-local-work", "s1");
    assert_eq!(
        LocalWorkRule::note_blocks(Some(&note), "s1"),
        NoteBlock::Block
    );
    assert_eq!(
        LocalWorkRule::note_blocks(Some(&note), "s2"),
        NoteBlock::ClearAndAllow
    );
}

#[test]
fn waiting_skill_strips_plugin_prefix() {
    let note = LocalWorkRule::missing_skill_note("prw:prw-local-work", "s1");
    assert_eq!(
        LocalWorkRule::waiting_skill(&note).as_deref(),
        Some("prw-local-work")
    );
}

#[test]
fn should_start_requires_local_unblocked_and_no_file() {
    assert!(LocalWorkRule::should_start(true, false, false));
    assert!(!LocalWorkRule::should_start(true, true, false));
    assert!(!LocalWorkRule::should_start(false, false, false));
    assert!(!LocalWorkRule::should_start(true, false, true));
}
