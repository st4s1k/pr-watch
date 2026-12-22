use prw_dev::loops::kept::Kept;

#[test]
fn a_kept_commit_reads_back_for_its_own_part_only() {
    let kept = Kept {
        part: 2,
        round: 1,
        finds: 3,
        sha: "sha1".into(),
        text: "one\ntwo".into(),
    };
    assert_eq!(Kept::of(&kept.line(), 2), Some(kept.clone()));
    assert_eq!(Kept::of(&kept.line(), 3), None);
    assert_eq!(Kept::of("", 2), None);
}
