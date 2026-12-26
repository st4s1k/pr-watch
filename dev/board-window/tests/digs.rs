use crate::common::Tools;
use crate::queueworld::{json_of, last, ready, World};
use prw_dev::cmds::digadd::DigAdd;
use prw_dev::digscard::DigsCard;
use prw_dev::loops::digs::{in_order, start_with, step, Dig, DigWorld, Real, DIG};
use prw_dev::reader::gateheld::GatePause;
use prw_dev::session::End;
use prw_ui::theme::Tone;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

const TOPIC: &str = "# slow\n\nState: open (after a). Opened: 2026-11-01\n\nIt is slow.\n";

fn topic_file(w: &World) -> PathBuf {
    let at = w.clone.join("dev/topics/slow.md");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(&at, TOPIC).unwrap();
    at
}

#[test]
fn dig_add_writes_item_and_line() {
    let w = ready("dig-add");
    let file = topic_file(&w);
    let args = ["slow".to_string(), "why it is slow".to_string()];
    assert_eq!(DigAdd::main(&w.q.tools, &args), 0);
    let dig = json_of(&w.q, "digs/slow.json");
    assert_eq!(dig["topic"], "slow");
    assert_eq!(dig["brief"], "why it is slow");
    assert_eq!(dig["state"], "queued");
    assert_eq!(dig["tries"], 0);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        TOPIC.replace("2026-11-01\n", "2026-11-01\nDig: queued\n")
    );
    assert_eq!(last(&w), "dig queued: slow");
    assert_eq!(DigAdd::main(&w.q.tools, &args), 1, "queued twice");
    let none = ["gone".to_string(), "x".to_string()];
    assert_eq!(DigAdd::main(&w.q.tools, &none), 1, "no topic file");
}

#[test]
fn mark_off_drops_the_line() {
    let w = ready("dig-mark");
    let file = topic_file(&w);
    DigAdd::mark(&file, true);
    DigAdd::mark(&file, true);
    assert_eq!(
        fs::read_to_string(&file)
            .unwrap()
            .matches("Dig: queued")
            .count(),
        1
    );
    DigAdd::mark(&file, false);
    assert_eq!(fs::read_to_string(&file).unwrap(), TOPIC);
}

#[test]
fn file_dig_text_reads_from_dig_heading_only() {
    let w = ready("dig-text");
    let file = topic_file(&w);
    assert_eq!(Real::file_dig_text(&file), None);
    fs::write(&file, format!("{TOPIC}\n## Dig\nfirst\n")).unwrap();
    assert_eq!(
        Real::file_dig_text(&file).as_deref(),
        Some("## Dig\nfirst\n")
    );
    fs::write(
        &file,
        format!(
            "{}\n## Dig\nfirst\n",
            TOPIC.replace("It is slow.", "Still slow.")
        ),
    )
    .unwrap();
    assert_eq!(
        Real::file_dig_text(&file).as_deref(),
        Some("## Dig\nfirst\n")
    );
    fs::write(&file, format!("{TOPIC}\n## Dig\nfirst\nsecond\n")).unwrap();
    assert_eq!(
        Real::file_dig_text(&file).as_deref(),
        Some("## Dig\nfirst\nsecond\n")
    );
}

fn dig(topic: &str, queued: &str) -> Dig {
    Dig {
        topic: topic.into(),
        brief: "why".into(),
        queued: queued.into(),
        tries: 0,
        state: Dig::QUEUED.into(),
    }
}

#[derive(Default)]
struct Kit {
    digs: Vec<Dig>,
    states: HashMap<String, String>,
    end: Option<End>,
    before: Option<String>,
    after: Option<String>,
    ran: Vec<String>,
    dropped: Vec<String>,
    unmarked: Vec<String>,
    promoted: Vec<String>,
}

impl Kit {
    fn with(digs: &[(&str, &str)]) -> Kit {
        let mut kit = Kit::default();
        for (n, (topic, state)) in digs.iter().enumerate() {
            kit.digs
                .push(dig(topic, &format!("2026-11-0{} 10:00", n + 1)));
            kit.states.insert(topic.to_string(), state.to_string());
        }
        kit
    }
}

impl DigWorld for Kit {
    fn digs(&mut self) -> Vec<Dig> {
        self.digs.clone()
    }
    fn topic_state(&mut self, topic: &str) -> Option<String> {
        self.states.get(topic).cloned()
    }
    fn dig_text(&mut self, _topic: &str) -> Option<String> {
        if self.ran.is_empty() {
            self.before.clone()
        } else {
            self.after.clone()
        }
    }
    fn run(&mut self, d: &Dig) -> End {
        self.ran.push(d.topic.clone());
        self.end.clone().unwrap_or_default()
    }
    fn put(&mut self, d: &Dig) {
        let at = self.digs.iter().position(|old| old.topic == d.topic);
        self.digs[at.unwrap()] = d.clone();
    }
    fn drop_dig(&mut self, topic: &str, why: &str) {
        self.digs.retain(|d| d.topic != topic);
        self.dropped.push(why.into());
    }
    fn unmark(&mut self, topic: &str) {
        self.unmarked.push(topic.into());
    }
    fn promote(&mut self, topic: &str) {
        self.promoted.push(topic.into());
    }
    fn say(&mut self, _line: &str) {}
}

#[test]
fn open_topic_goes_first() {
    let mut w = Kit::with(&[("a", "asking"), ("b", "open")]);
    assert!(step(&mut w));
    assert_eq!(w.ran, ["b"]);
}

#[test]
fn gone_topic_drops_its_dig() {
    let mut w = Kit::default();
    w.digs.push(dig("c", "2026-11-03 10:00"));
    assert!(!step(&mut w));
    assert_eq!(w.ran, Vec::<String>::new());
    assert_eq!(w.dropped, ["dig dropped: topic c gone"]);
    assert_eq!(w.unmarked, ["c"]);
}

#[test]
fn no_section_twice_parks() {
    let mut w = Kit::with(&[("a", "waiting")]);
    assert!(step(&mut w));
    assert_eq!((w.digs[0].tries, w.digs[0].state.as_str()), (1, "queued"));
    assert!(step(&mut w));
    assert_eq!((w.digs[0].tries, w.digs[0].state.as_str()), (2, "parked"));
    assert!(!step(&mut w), "a parked dig runs no more");
    assert_eq!(w.ran.len(), 2);
}

#[test]
fn a_cut_off_dig_counts_no_try_and_lets_the_builds_go_on() {
    let mut w = Kit::with(&[("a", "waiting")]);
    w.end = Some(End {
        offline: true,
        ..End::default()
    });
    assert!(!step(&mut w));
    assert_eq!((w.digs[0].tries, w.digs[0].state.as_str()), (0, "queued"));
}

#[test]
fn section_written_ends_the_dig() {
    let mut w = Kit::with(&[("a", "open")]);
    w.after = Some("## Dig\nfound\n".into());
    assert!(step(&mut w));
    assert_eq!(w.digs, Vec::<Dig>::new());
    assert_eq!(w.dropped, ["dig done: a"]);
    assert_eq!(w.unmarked, ["a"]);
    assert_eq!(w.promoted, ["a"]);
}

#[test]
fn real_promote_flips_open_topic_to_asking_and_keeps_asking_unchanged() {
    let tools = Tools::new("dig-promote");
    tools.file("topics/plain.md", "# plain\n\nState: open\n\nBody.\n");
    tools.file(
        "topics/high.md",
        "# high\n\nState: open, high (note). Opened: 2026-12-20\n\nBody.\n",
    );
    tools.file(
        "topics/already.md",
        "# already\n\nState: asking, high (note). Opened: 2026-12-20\n\nBody.\n",
    );
    let mut real = Real::at(tools.path());
    real.promote("plain");
    real.promote("high");
    real.promote("already");
    assert_eq!(
        fs::read_to_string(tools.path().join("topics/plain.md")).unwrap(),
        "# plain\n\nState: asking\n\nBody.\n"
    );
    assert_eq!(
        fs::read_to_string(tools.path().join("topics/high.md")).unwrap(),
        "# high\n\nState: asking, high (note). Opened: 2026-12-20\n\nBody.\n"
    );
    assert_eq!(
        fs::read_to_string(tools.path().join("topics/already.md")).unwrap(),
        "# already\n\nState: asking, high (note). Opened: 2026-12-20\n\nBody.\n"
    );
}

#[test]
fn a_second_dig_that_is_cut_off_stays_queued() {
    let mut w = Kit::with(&[("a", "waiting")]);
    w.before = Some("## Dig\nfirst\n".into());
    w.after = Some("## Dig\nfirst\n".into());
    w.end = Some(End {
        offline: true,
        ..End::default()
    });
    assert!(!step(&mut w));
    assert_eq!((w.digs[0].tries, w.digs[0].state.as_str()), (0, "queued"));
    assert_eq!(w.dropped, Vec::<String>::new());
    assert_eq!(w.unmarked, Vec::<String>::new());
}

#[test]
fn a_second_dig_that_writes_nothing_counts_a_try() {
    let mut w = Kit::with(&[("a", "waiting")]);
    w.before = Some("## Dig\nfirst\n".into());
    w.after = Some("## Dig\nfirst\n".into());
    assert!(step(&mut w));
    assert_eq!((w.digs[0].tries, w.digs[0].state.as_str()), (1, "queued"));
    assert_eq!(w.dropped, Vec::<String>::new());
    assert_eq!(w.unmarked, Vec::<String>::new());
}

#[test]
fn a_second_dig_that_writes_its_section_is_done() {
    let mut w = Kit::with(&[("a", "waiting")]);
    w.before = Some("## Dig\nfirst\n".into());
    w.after = Some("## Dig\nfirst\n\nsecond\n".into());
    assert!(step(&mut w));
    assert_eq!(w.digs, Vec::<Dig>::new());
    assert_eq!(w.dropped, ["dig done: a"]);
    assert_eq!(w.unmarked, ["a"]);
}

#[test]
fn digs_read_by_the_board() {
    let tools = Tools::new("digs-read");
    for topic in ["b", "a"] {
        let queue = tools.path().join("queue");
        dig(topic, "2026-11-01 10:00").write(&queue).unwrap();
    }
    tools.file("queue/digs/broken.json", "{");
    let read: Vec<String> = Real::at(tools.path())
        .digs()
        .into_iter()
        .map(|d| d.topic)
        .collect();
    assert_eq!(read, ["a", "b"]);
}

#[test]
fn start_spawns_one_dig_session() {
    let spawned = std::cell::RefCell::new(Vec::new());
    let said = start_with(
        &PathBuf::from("/t"),
        |_| false,
        true,
        |name, command| {
            spawned.borrow_mut().push(format!("{name} {command}"));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(spawned.borrow().len(), 1);
    assert!(spawned.borrow()[0].starts_with("pr-watch-dig "));
    assert!(spawned.borrow()[0].ends_with(" run dig"));
    assert!(said.starts_with("dig started"));
}

#[test]
fn start_while_one_runs_spawns_none() {
    let said = start_with(
        &PathBuf::from("/t"),
        |name| name == DIG,
        true,
        |_, _| panic!("a second dig"),
    )
    .unwrap();
    assert_eq!(said, "a dig already runs");
    let none = start_with(
        &PathBuf::from("/t"),
        |_| false,
        false,
        |_, _| panic!("no dig waits"),
    )
    .unwrap();
    assert_eq!(none, "no dig waits");
}

#[test]
fn in_order_puts_open_topics_first_and_parked_last() {
    let mut parked = dig("p", "2026-11-01 09:00");
    parked.state = Dig::PARKED.into();
    let all = vec![
        parked,
        dig("a", "2026-11-02 10:00"),
        dig("b", "2026-11-03 10:00"),
    ];
    let states = |topic: &str| if topic == "b" { "open" } else { "waiting" }.to_string();
    let order: Vec<String> = in_order(&all, &states)
        .into_iter()
        .map(|d| d.topic)
        .collect();
    assert_eq!(order, ["b", "a", "p"]);
}

#[test]
fn a_running_dig_says_running_and_its_minutes() {
    let mut d = dig("a", "2026-11-01 10:00");
    d.state = Dig::RUNNING.into();
    assert_eq!(
        DigsCard::words(&d, None, Some(13), None),
        [("Running · 13 min".to_string(), Tone::Green)]
    );
    assert_eq!(
        DigsCard::words(&d, None, None, None),
        [("Queued".to_string(), Tone::Plain)]
    );
}

#[test]
fn a_gated_dig_says_the_usage_gate_and_when() {
    let gate = GatePause {
        until: "17:35".into(),
        next_look: "18:00".into(),
    };
    assert_eq!(
        DigsCard::words(&dig("a", "x"), None, None, Some(&gate)),
        [
            ("Waits for the usage gate".to_string(), Tone::Amber),
            ("back 17:35".to_string(), Tone::Plain)
        ]
    );
}

#[test]
fn a_queued_dig_names_the_one_ahead() {
    assert_eq!(
        DigsCard::words(&dig("b", "x"), Some("a"), None, None),
        [
            ("Queued".to_string(), Tone::Plain),
            ("next after a".to_string(), Tone::Plain)
        ]
    );
}

#[test]
fn a_dig_session_takes_no_runner_pause() {
    assert_eq!(prw_dev::loops::digs::flags().pauses, Some(String::new()));
}

fn held_while(
    w: &World,
    save: impl FnOnce() + Send,
    on_origin_now: impl Fn() -> String,
) -> (String, String) {
    let lock = w.q.tools.join("state/queue-folder.lock.d");
    let (told, heard) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        let mut during = String::new();
        let held = prw_dev::cmds::files::with_lock(&lock, || {
            let saver = s.spawn(move || {
                told.send(()).unwrap();
                save();
            });
            heard.recv().unwrap();
            during = on_origin_now();
            saver
        })
        .unwrap();
        held.join().unwrap();
        (during, on_origin_now())
    })
}

#[test]
fn a_dig_add_save_waits_for_the_queue_folder_lock() {
    let w = ready("dig-add-lock");
    topic_file(&w);
    let tools = w.q.tools.clone();
    let (during, after) = held_while(
        &w,
        move || {
            let args = ["slow".to_string(), "why".to_string()];
            assert_eq!(DigAdd::main(&tools, &args), 0);
        },
        || last(&w),
    );
    assert_ne!(during, "dig queued: slow");
    assert_eq!(after, "dig queued: slow");
}

#[test]
fn a_dig_put_and_drop_wait_for_the_queue_folder_lock() {
    let w = ready("dig-put-lock");
    let tools = w.q.tools.clone();
    let mut d = dig("slow", "2026-11-01 10:00");
    d.state = "parked".into();
    let for_put = d.clone();
    let put_tools = tools.clone();
    let (during, after) = held_while(&w, move || Real::at(&put_tools).put(&for_put), || last(&w));
    assert_ne!(during, "dig parked: slow");
    assert_eq!(after, "dig parked: slow");
    let (during, after) = held_while(
        &w,
        move || Real::at(&tools).drop_dig("slow", "dig dropped: slow"),
        || last(&w),
    );
    assert_eq!(during, "dig parked: slow");
    assert_eq!(after, "dig dropped: slow");
}

#[test]
fn dig_add_refuses_traversal_separator_and_nul_slugs() {
    let w = ready("dig-add-bad-slug");
    let evil = w.clone.join("dev/evil.md");
    fs::write(&evil, TOPIC).unwrap();
    let nested = w.clone.join("dev/topics/a/b.md");
    fs::create_dir_all(nested.parent().unwrap()).unwrap();
    fs::write(&nested, TOPIC).unwrap();
    for bad in ["../evil", "a/b", "a\\b", "a\0b", "..", ".", ""] {
        let args = [bad.to_string(), "why".to_string()];
        assert_eq!(
            DigAdd::main(&w.q.tools, &args),
            1,
            "slug {bad:?} must be refused"
        );
    }
    assert_eq!(fs::read_to_string(&evil).unwrap(), TOPIC);
    assert_eq!(fs::read_to_string(&nested).unwrap(), TOPIC);
    assert!(!w.q.pairs.root.join("evil.json").exists());
}
