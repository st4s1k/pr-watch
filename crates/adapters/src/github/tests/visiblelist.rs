use prw_core::githost::VisibleRepo;
use serde_json::json;

use super::VisibleList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let items = vec![
        json!({"full_name": "o/api", "private": false, "archived": false}),
        json!({"full_name": "o/secret", "private": true, "archived": false}),
        json!({"full_name": "o/old", "private": false, "archived": true}),
        json!({"full_name": "o/odd"}),
        json!({"private": true}),
    ];
    assert_eq!(
        VisibleList::read(&items),
        [
            VisibleRepo {
                repo: "o/api".into(),
                private: false,
            },
            VisibleRepo {
                repo: "o/secret".into(),
                private: true,
            },
            VisibleRepo {
                repo: "o/odd".into(),
                ..VisibleRepo::default()
            },
        ]
    );
}
