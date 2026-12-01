use crate::common::Tools;
use crate::queueworld::{json_of, last, ready, World};
use prw_dev::cmds::digadd::DigAdd;
use prw_dev::loops::digs::{step, Dig, DigWorld, Real};
use prw_dev::session::End;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

const TOPIC: &str = "# slow\n\nState: waiting (after a). Opened: 2026-11-01\n\nIt is slow.\n";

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
    section: bool,
    ran: Vec<String>,
    dropped: Vec<String>,
    unmarked: Vec<String>,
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
    fn has_dig(&mut self, _topic: &str) -> bool {
        self.section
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
    fn say(&mut self, _line: &str) {}
}

#[test]
fn open_topic_goes_first() {
    let mut w = Kit::with(&[("a", "waiting"), ("b", "open")]);
    assert!(step(&mut w));
    assert_eq!(w.ran, ["b"]);
}

#[test]
fn settled_topic_drops_its_dig() {
    let mut w = Kit::with(&[("a", "settled, high (x)"), ("b", "closed")]);
    w.digs.push(dig("c", "2026-11-03 10:00"));
    assert!(!step(&mut w));
    assert_eq!(w.ran, Vec::<String>::new());
    assert_eq!(
        w.dropped,
        [
            "dig dropped: topic a settled",
            "dig dropped: topic b closed",
            "dig dropped: topic c gone"
        ]
    );
    assert_eq!(w.unmarked, ["a", "b", "c"]);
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
    let mut w = Kit::with(&[("a", "waiting")]);
    w.section = true;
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
