use super::*;

#[test]
fn a_value_with_no_preset_reads_other_in_the_unit_that_makes_it_whole() {
    let one = Interval::view("check", "90", &[]);
    assert_eq!(
        (
            one["other"].clone(),
            one["number"].clone(),
            one["unit"].clone()
        ),
        (json!(true), json!("1.5"), json!("60"))
    );
    let two = Interval::view("check", "7200", &[]);
    assert_eq!(
        (
            two["other"].clone(),
            two["number"].clone(),
            two["unit"].clone()
        ),
        (json!(true), json!("2"), json!("3600"))
    );
    let preset = Interval::view("check", "300", &[]);
    assert_eq!(
        (preset["other"].clone(), preset["number"].clone()),
        (json!(false), json!(""))
    );
    assert_eq!(preset["choices"][2]["on"], json!(true));
}

#[test]
fn a_value_that_is_not_whole_seconds_of_a_tenth_says_so() {
    assert!(!Interval::view("update", "100", &[])["exact"]
        .as_bool()
        .unwrap());
    assert!(Interval::view("update", "420", &[])["exact"]
        .as_bool()
        .unwrap());
}
