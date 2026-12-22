use super::*;

#[test]
fn a_written_source_reads_back_as_the_same_repo() {
    let source = ReferenceSource {
        name: "team/designs",
    }
    .to_string();
    assert_eq!(source, "reference repos:team/designs");
    assert_eq!(
        ReferenceSource::of(&source).map(|read| read.name),
        Some("team/designs")
    );
}

#[test]
fn another_source_names_no_reference_repo() {
    assert!(ReferenceSource::of("loop").is_none());
}
