use super::*;

fn thread(id: &str, answered: bool) -> Thread {
    Thread {
        id: id.into(),
        answered,
        ..Thread::default()
    }
}

#[test]
fn a_thread_our_reply_ends_is_not_work_for_a_new_session() {
    let threads = [thread("a", true), thread("b", false)];
    let ids: Vec<String> = Open::unanswered(&threads)
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, ["b"]);
}

#[test]
fn first_prompt_names_the_story_work_folder_with_decisions() {
    let dir = std::env::temp_dir().join(format!("prw-fix-msg-work-{}", std::process::id()));
    let state_dir = prw_types::statedir::StateDir::new(dir.join("state"));
    std::fs::create_dir_all(dir.join("state")).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let key = prw_types::ticketkey::TicketKey::parse_unit("API-8139")
        .unwrap()
        .0;
    prw_store::story::Story::of(&conn, &key)
        .decide(
            &mut conn,
            &prw_store::story::Decision {
                text: "saves the output in the ticket folder",
                link: "",
                question: None,
                settles: None,
            },
            1_700_000_000,
        )
        .unwrap();
    let reg = prw_store::registry::Registry::default();
    let ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: 1_700_000_000,
        auto_work: prw_store::check::AutoWork::default(),
        auto_branch: prw_store::check::AutoBranch::default(),
    };
    let picture = Picture {
        ticket: Some(key.clone()),
        ..Picture::default()
    };
    let open = Open {
        items: vec![OpenItem {
            id: "f1".into(),
            kind: "finding".into(),
            mark: "f1".into(),
        }],
        threads: vec![],
    };
    let prompt = open.first_prompt(&ctx, "ops#310", &picture, None, None);
    let expected = state_dir.ticket_work(&key).display().to_string();
    assert!(prompt.contains(&expected), "{prompt}");
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn pr_fix_skill_rule_7_names_the_cards_chat_never_this_session() {
    let skill = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../skills-prw/prw-pr-fix/SKILL.md"),
    )
    .unwrap();
    let start = skill
        .find("7. **A question to someone outside GitHub")
        .unwrap();
    let end = skill.find("8. **A GitHub step").unwrap();
    let rule_7 = &skill[start..end];
    assert!(
        rule_7.contains(
            "Press Chat on this card, paste the accounts rows. The fix session then fixes the record."
        ),
        "{rule_7}"
    );
    assert!(!rule_7.to_lowercase().contains("this session"), "{rule_7}");
}
