use super::SECTIONS;
use prw_settings::labels::Labels;

#[test]
fn the_sections_have_the_keys_and_names_undo_last_save_words_them_with() {
    let ours: Vec<(&str, &str)> = SECTIONS.iter().map(|s| (s.key, s.label)).collect();
    assert_eq!(ours, Labels::ALL);
}
