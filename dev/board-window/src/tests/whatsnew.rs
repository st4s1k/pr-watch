use super::*;

#[test]
fn same_title_with_parts_is_one_line() {
    let lines = join(&[("T", "Parts 3 and 4 of 5. x"), ("T", "Part 2 of 5. y")]);
    assert_eq!(lines, ["T (parts 2 to 4 of 5)"]);
    assert_eq!(head(lines.len()), "Devboard updated: 1 change");
    assert_eq!(
        join(&[("T", "Part 2 of 5. y"), ("T", "Part 2 of 5. z")]),
        ["T (part 2 of 5)"]
    );
}

#[test]
fn same_title_without_parts_ends_x2() {
    let lines = join(&[("A", ""), ("U", "no parts"), ("B", ""), ("U", "")]);
    assert_eq!(lines, ["A", "U ×2", "B"]);
}

#[test]
fn part_commits_with_their_own_subjects_are_one_line() {
    let lines = join(&[
        ("T, part 2: b", "Part 2 of 4.\n\nx"),
        ("T, part 1: a", "Part 1 of 4.\n\ny"),
    ]);
    assert_eq!(lines, ["T (parts 1 to 2 of 4)"]);
    assert_eq!(
        join(&[("T, part 2: b", "Part 2 of 4.\n\nx")]),
        ["T, part 2: b"]
    ); // one part names its words
}
