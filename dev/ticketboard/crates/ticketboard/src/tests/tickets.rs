use super::*;
use crate::fake::{Fake, TICKETS};

#[test]
fn an_export_says_its_ticket() {
    let fake = Fake::new();
    let text = fake.read(Path::new(
        "/fixture/tickets/acme-invoices/ABC-100/ABC-100.xml",
    ));
    let xml = Xml::read(text.as_deref()).expect("the export has an item");
    assert_eq!(
        (
            xml.key.as_str(),
            xml.kind.as_str(),
            xml.parent.as_str(),
            xml.status.as_str()
        ),
        ("ABC-100", "Story", "ABC-90", "In Progress")
    );
    assert_eq!(xml.subtasks, ["ABC-101", "ABC-102", "ABC-103"]);
    let escaped = Xml::read(Some(
        "<item><key>ABC-1</key><summary>A &amp; B &lt;c&gt;</summary></item>",
    ))
    .expect("an item");
    assert_eq!(escaped.summary, "A & B <c>");
    assert!(Xml::read(Some("<rss></rss>")).is_none() && Xml::read(None).is_none());
}

#[test]
fn the_folder_is_walked_top_down_and_a_story_folder_is_the_nearest_with_a_work_md() {
    let fake = Fake::new();
    let tickets = Tickets::read(&fake, Path::new(TICKETS));
    let names: Vec<&str> = tickets
        .order
        .iter()
        .map(|d| d.strip_prefix(TICKETS).unwrap_or(d).to_str().unwrap_or(""))
        .collect();
    assert_eq!(&names[..3], ["", "acme-invoices", "acme-invoices/ABC-100"]);
    let story = Path::new(TICKETS).join("acme-invoices/ABC-100");
    assert_eq!(tickets.story_folder("ABC-103"), Some(story.clone()));
    assert_eq!(tickets.story_folder("ABC-999"), None);
    assert_eq!(tickets.story_index().get("ABC-102"), Some(&story)); // a subtask: its story's folder
                                                                    // no WORK.md above it: the export's own folder
    assert_eq!(
        tickets.story_folder("ABC-111"),
        Some(Path::new(TICKETS).join("acme-invoices/ABC-90/ABC-110"))
    );
}
