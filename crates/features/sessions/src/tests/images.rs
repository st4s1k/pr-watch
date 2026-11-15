use super::*;

#[test]
fn the_answer_names_the_count_and_the_room() {
    let answer =
        "Deleted Images:\ndeleted: sha256:a\ndeleted: sha256:b\n\nTotal reclaimed space: 1.4GB\n";
    assert_eq!(Images::removed(answer), Some((2, "1.4GB".into())));
    assert_eq!(Images::removed("Total reclaimed space: 0B\n"), None);
}
