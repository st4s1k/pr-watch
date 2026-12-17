use proptest::prelude::*;
use testkit::Texts;

use super::IssueXml;

fn exports() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&[
            "<item>",
            "</item>",
            "<comment ",
            "author=\"",
            "created=\"",
            "</comment>",
            "<issuelink>",
            "<issuekey>",
            "</issuekey>",
            "<subtask>",
            "</subtask>",
            "<customfieldname>Team</customfieldname>",
            "<customfieldvalues>",
            "</customfieldvalues>",
            "<![CDATA[",
            "]]>",
            "&#x",
            "&#",
            "&nbsp;",
            ";",
            "<br/>",
            "<li>",
            "</td>",
        ])
        .samples(&[
            "<item><title>Fix it</title><subtask>PRJ-2</subtask><issuelink><issuekey>PRJ-3</issuekey></issuelink><comments><comment author=\"ann\" created=\"2026-01-01\">Caf\u{e9} &amp; <b>bold</b></comment></comments><customfieldname>Team</customfieldname><customfieldvalues><customfieldvalue>Orders</customfieldvalue></customfieldvalues></item>",
            "<description><![CDATA[<p>one</p><ul><li>two &#x41; &#233;</li></ul><table><tr><td>a</td><td>b</td></tr></table>]]></description>",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn an_export_is_read_field_by_field_without_stopping(text in exports()) {
        let xml = IssueXml::of(&text);
        let item = xml.item();
        for tag in ["title", "comment", "subtask", "customfieldvalues", "item", ""] {
            let _ = item.field(tag);
            let _ = xml.all(tag);
        }
        let _ = xml.subtasks();
        let _ = xml.links();
        let _ = xml.comments();
        let _ = xml.team();
        let _ = IssueXml::text(&text);
        prop_assert_eq!(IssueXml::text(&text), IssueXml::text(&text));
    }

    #[test]
    fn a_text_without_marks_is_decoded_to_itself(text in exports()) {
        if !text.contains('&') {
            prop_assert_eq!(IssueXml::decode(&text), text);
        }
    }
}
