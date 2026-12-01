use std::path::PathBuf;

use prw_core::git::MockGit;
use prw_core::jirarest::MockJiraRest;
use serde_json::json;

use super::*;

fn xml(key: &str, kind: &str, parent: &str, team: &str) -> String {
    let parent = if parent.is_empty() {
        String::new()
    } else {
        format!("<parent id=\"9\">{parent}</parent>")
    };
    format!("<rss><channel><item><key id=\"1\">{key}</key><type id=\"5\">{kind}</type>{parent}<customfield><customfieldname>Team</customfieldname><customfieldvalues>{team}</customfieldvalues></customfield></item></channel></rss>")
}

fn jira(story_team: &'static str, epic_team: &'static str) -> MockJiraRest {
    let mut rest = MockJiraRest::new();
    rest.expect_text().returning(move |path, _| {
        Ok(if path.contains("PRJ-100") {
            xml("PRJ-100", "Epic", "", epic_team)
        } else {
            xml("PRJ-1", "Story", "PRJ-100", story_team)
        })
    });
    rest
}

struct World {
    root: PathBuf,
    state_dir: StateDir,
}

impl World {
    fn new(name: &str) -> World {
        let root = std::env::temp_dir().join(format!("prw-export-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("state")).unwrap();
        let config = json!({"jira_team": "Mine", "tickets_dir": root.join("tickets"),
            "repos": [{"repo": "acme/acme-orders", "name": "orders"}]});
        fs::write(root.join("state/config.json"), config.to_string()).unwrap();
        World {
            state_dir: StateDir::new(root.join("state")),
            root,
        }
    }

    fn sync(&self, rest: &MockJiraRest, git: Option<&dyn Git>, service: Option<&str>) -> String {
        let filing = Filing::of(&self.state_dir).unwrap();
        Export::new(rest, git, &self.state_dir)
            .sync(&filing, "PRJ-1", service)
            .unwrap()
    }

    fn holds(&self, file: &str) -> bool {
        self.root.join("tickets").join(file).is_file()
    }

    fn folder(&self, of: &str) -> PathBuf {
        let folder = self.root.join("tickets").join(of);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn sync_compares_the_folder_part_of_the_repo_not_its_short_name() {
    let w = World::new("part");
    w.sync(&jira("", "Other"), None, Some("acme-orders"));
    assert!(w.holds("acme-orders/PRJ-100/PRJ-1/PRJ-1.xml"));
    let w = World::new("short");
    w.sync(&jira("", "Other"), None, Some("orders"));
    assert!(w.holds("_external/orders/PRJ-100/PRJ-1/PRJ-1.xml"));
    assert_eq!(
        Filing::why_external("orders", "PRJ-1", "", "Mine"),
        "Service orders is not ours and the Team of PRJ-1 is '<absent>', not Mine, so it goes under _external/"
    );
}

#[test]
fn the_storys_own_team_decides_and_the_epics_never_does() {
    let w = World::new("mine");
    w.sync(&jira("Mine", "Other"), None, Some("billing"));
    assert!(w.holds("billing/PRJ-100/PRJ-1/PRJ-1.xml"));
    assert!(w.holds("billing/PRJ-100/PRJ-100.xml"));
    let w = World::new("theirs");
    w.sync(&jira("Other", "Mine"), None, Some("billing"));
    assert!(w.holds("_external/billing/PRJ-100/PRJ-1/PRJ-1.xml"));
    assert!(w.holds("_external/billing/PRJ-100/PRJ-100.xml"));
}

#[test]
fn a_story_folder_that_exists_is_written_into_whatever_service_is_named() {
    let w = World::new("there");
    w.folder("acme-orders/PRJ-100/PRJ-1");
    w.sync(&jira("Other", "Other"), None, Some("billing"));
    assert!(w.holds("acme-orders/PRJ-100/PRJ-1/PRJ-1.xml"));
    assert!(w.holds("acme-orders/PRJ-100/PRJ-100.xml"));
    assert!(!w.root.join("tickets/_external").exists());
    assert!(!w.root.join("tickets/billing").exists());
}

#[test]
fn of_two_story_folders_the_one_with_work_md_wins_else_the_one_outside_external() {
    let w = World::new("two");
    let outside = w.folder("acme-orders/PRJ-100/PRJ-1");
    let external = w.folder("_external/billing/PRJ-1");
    let synced = || {
        w.sync(&jira("Other", "Other"), None, Some("x"));
        let found = (
            outside.join("PRJ-1.xml").is_file(),
            external.join("PRJ-1.xml").is_file(),
        );
        let _ = fs::remove_file(outside.join("PRJ-1.xml"));
        let _ = fs::remove_file(external.join("PRJ-1.xml"));
        found
    };
    fs::write(outside.join("WORK.md"), "w").unwrap();
    assert_eq!(synced(), (true, false));
    fs::remove_file(outside.join("WORK.md")).unwrap();
    assert_eq!(synced(), (true, false));
    fs::write(external.join("WORK.md"), "w").unwrap();
    assert_eq!(synced(), (false, true));
}

#[test]
fn with_no_service_named_the_repo_you_stand_in_is_the_service() {
    let w = World::new("here");
    let mut git = MockGit::new();
    git.expect_top_level()
        .returning(|_| Some(PathBuf::from("/code/billing")));
    w.sync(&jira("Mine", "Other"), Some(&git), None);
    assert!(w.holds("billing/PRJ-100/PRJ-1/PRJ-1.xml"));
    let w = World::new("lost");
    let filing = Filing::of(&w.state_dir).unwrap();
    let rest = jira("Mine", "Other");
    let refused = Export::new(&rest, None, &w.state_dir)
        .sync(&filing, "PRJ-1", None)
        .unwrap_err();
    assert!(
        refused.line.contains("cannot tell which service"),
        "{}",
        refused.line
    );
}

#[test]
fn text_prints_the_description_and_comments_and_what_each_replies_to() {
    let mut rest = MockJiraRest::new();
    let said = |words: &str| {
        json!({"type": "doc", "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": words}]}]})
    };
    let issue = json!({"key": "PRJ-1", "fields": {"summary": "A story",
        "status": {"name": "To Do"}, "description": said("Plain words"),
        "comment": {"total": 2, "comments": [
            {"id": "7", "author": {"displayName": "Ann"}, "created": "2026-10-27", "body": said("Hello")},
            {"id": "8", "parentId": "7", "author": {"displayName": "Bob"}, "created": "2026-10-28",
             "body": said("Hi back")}]}}});
    rest.expect_get().returning(move |_| Ok(issue.clone()));
    let w = World::new("text");
    let out = Export::new(&rest, None, &w.state_dir)
        .text(&["PRJ-1"])
        .unwrap();
    for part in [
        "===== PRJ-1 | To Do | A story",
        "Plain words",
        "comments: 2",
        "--- comment 7 by Ann 2026-10-27\n",
        "--- comment 8 by Bob 2026-10-28, reply to 7\n",
        "Hello",
    ] {
        assert!(out.contains(part), "{part}: {out}");
    }
}
