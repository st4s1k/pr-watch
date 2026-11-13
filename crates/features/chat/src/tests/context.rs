use super::*;

#[test]
fn both_chats_write_by_the_writing_std_skill() {
    for (name, template) in [("new ticket", NEW_TICKET_TEXT), ("ticket", TICKET_TEXT)] {
        assert_eq!(
            template.matches("prw-writing-std skill").count(),
            1,
            "the {name} chat's prompt names the skill once"
        );
    }
}
