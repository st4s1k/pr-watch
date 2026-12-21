use super::{Part, Sections};

fn part(n: Option<u32>, title: &str) -> Part {
    Part {
        n,
        title: title.into(),
        gist: format!("`{title}` gist"),
        text: "text".into(),
    }
}

#[test]
fn the_panel_counts_its_steps_and_rules_and_says_where_the_text_came_from() {
    let sections = Sections {
        steps: vec![part(Some(1), "Read"), part(Some(2), "Plan")],
        throughout: vec![part(None, "Always")],
        from: "SKILL.md of the release",
        installed: false,
        edited: false,
    };
    let view = serde_json::to_value(sections.to_how("prw-pr-review")).unwrap();
    assert_eq!(
        view["about"],
        "2 steps and 1 rule that apply throughout · from SKILL.md of the release"
    );
    assert_eq!(view["steps"][1]["label"], "2 Plan");
    assert_eq!(view["steps"][1]["gist"], "Plan gist", "no code marks");
    assert_eq!(view["throughout"][0]["label"], "Always");
    assert_eq!(view["edited"], false);
}

#[test]
fn a_text_with_no_steps_counts_only_its_rules() {
    let sections = Sections {
        steps: vec![],
        throughout: vec![part(None, "a"), part(None, "b")],
        from: "SKILL.md of your installed copy",
        installed: true,
        edited: true,
    };
    assert_eq!(
        serde_json::to_value(sections.to_how("x")).unwrap()["about"],
        "2 rules that apply throughout · from SKILL.md of your installed copy"
    );
}
