use super::*;

fn asked(texts: &[&str]) -> Vec<One> {
    texts
        .iter()
        .map(|text| One {
            question: text.to_string(),
            ..One::default()
        })
        .collect()
}

#[test]
fn one_question_is_its_own_line_and_several_are_numbered() {
    assert_eq!(lines(&asked(&["Which?"])).unwrap().0, "Which?");
    assert_eq!(lines(&asked(&["A?", "B?"])).unwrap().0, "1. A? 2. B?");
    assert!(lines(&asked(&[])).is_err());
    assert!(lines(&asked(&["  "])).is_err());
}
