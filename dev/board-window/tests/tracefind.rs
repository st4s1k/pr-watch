use prw_dev::cmds::refactorfind::{Kind, Measure};
use prw_dev::cmds::tracefind::{pass, tools_item, ToolsPassWorld};
use std::fs;
use std::path::Path;

const DAY: &str = "2026-12-08";

#[derive(Default)]
struct Fake {
    queued: Vec<String>,
    paused: bool,
    added: Vec<String>,
    said: Vec<String>,
}

impl ToolsPassWorld for Fake {
    fn queued(&mut self) -> Vec<String> {
        self.queued.clone()
    }
    fn paused(&mut self) -> bool {
        self.paused
    }
    fn add(&mut self, text: &str) -> (bool, String) {
        self.added.push(text.to_string());
        (true, "added".into())
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

fn run(mut w: Fake) -> Fake {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/trace-day.jsonl");
    pass(&mut w, &fs::read_to_string(path).unwrap(), DAY);
    w
}

fn titles(w: &Fake) -> Vec<&str> {
    w.added
        .iter()
        .filter_map(|text| text.split("**").nth(1))
        .collect()
}

#[test]
fn the_pass_adds_at_most_three_items_each_with_its_number() {
    let w = run(Fake::default());
    assert_eq!(
        titles(&w),
        [
            "Make the session:build step faster",
            "Cut the tokens of session:build",
            "Find why cargo of Dev tabs show counts fails again and again",
        ]
    );
    let gains = ["46 min a day", "2700 k tokens a day", "2 fails a day"];
    for (text, gain) in w.added.iter().zip(gains) {
        assert!(text.contains("*(S · bug)*"), "{text}");
        assert!(text.contains(&format!("\nGain: {gain};")), "{text}");
        assert!(text.contains("\nFollows: DECISIONS \""), "{text}");
    }
    assert_eq!(w.said.len(), 3);
}

#[test]
fn a_find_with_no_number_gives_no_item() {
    let nothing = Measure {
        kind: Kind::Step,
        what: "cargo".into(),
        number: 0,
    };
    assert_eq!(tools_item(&nothing, DAY), None);
    let mut w = Fake::default();
    pass(&mut w, "", DAY);
    assert_eq!(w.added, Vec::<String>::new());
    assert_eq!(
        w.said,
        ["finder: the trace of 2026-12-08 shows nothing new to queue"]
    );
}

#[test]
fn an_item_already_queued_is_not_added_again() {
    let first = Measure {
        kind: Kind::Step,
        what: "session:build".into(),
        number: 1,
    };
    let (id, ..) = tools_item(&first, "2026-12-07").unwrap();
    let w = run(Fake {
        queued: vec![id],
        ..Fake::default()
    });
    assert_eq!(w.added.len(), 3);
    assert!(!titles(&w).contains(&"Make the session:build step faster"));
    assert!(titles(&w).contains(&"Check why guard stash refuses so often"));
}

#[test]
fn a_paused_finder_adds_nothing() {
    let w = run(Fake {
        paused: true,
        ..Fake::default()
    });
    assert_eq!(w.added, Vec::<String>::new());
    assert_eq!(w.said, ["finder: paused, no tools items from the trace"]);
}
