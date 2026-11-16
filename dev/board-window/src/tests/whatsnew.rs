use super::*;

#[test]
fn same_title_with_parts_is_one_line() {
    let lines = join(&[("T", "Parts 3 and 4 of 5. x"), ("T", "Part 2 of 5. y")]);
    assert_eq!(lines, ["T (parts 2 to 4 of 5)"]);
    assert_eq!(head(lines.len()), "Devboard updated: 1 change");
    assert_eq!(join(&[("T", "Part 2 of 5. y"), ("T", "Part 2 of 5. z")]), ["T (part 2 of 5)"]);
}

#[test]
fn same_title_without_parts_ends_x2() {
    let lines = join(&[("A", ""), ("U", "no parts"), ("B", ""), ("U", "")]);
    assert_eq!(lines, ["A", "U ×2", "B"]);
}
