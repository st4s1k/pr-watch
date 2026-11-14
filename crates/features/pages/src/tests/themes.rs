use super::*;

#[test]
fn a_family_of_one_mode_says_so_and_an_auto_says_what_it_shows() {
    let cosmic = Themes::view("cosmic");
    assert_eq!(cosmic["note"], "Cosmic is dark only");
    assert_eq!(cosmic["modes"][0]["off"], true);
    let spring = Themes::view("springauto");
    assert_eq!(
        spring["note"],
        "Auto: Spring by day, Spring Night by night, as macOS"
    );
    assert_eq!(spring["families"][2]["on"], true);
    assert_eq!(Themes::view("nonsense")["current"], "auto");
}
