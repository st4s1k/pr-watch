use prw_core::githost::VisibleRepo;

use super::VisibleList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    assert_eq!(
        VisibleList::read("o/api\tfalse\no/secret\ttrue\no/odd\t\nno-tab\n"),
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
