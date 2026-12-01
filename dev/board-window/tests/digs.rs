use crate::queueworld::{json_of, last, ready, World};
use prw_dev::cmds::digadd;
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
    assert_eq!(digadd::main(&w.q.tools, &args), 0);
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
    assert_eq!(digadd::main(&w.q.tools, &args), 1, "queued twice");
    let none = ["gone".to_string(), "x".to_string()];
    assert_eq!(digadd::main(&w.q.tools, &none), 1, "no topic file");
}

#[test]
fn mark_off_drops_the_line() {
    let w = ready("dig-mark");
    let file = topic_file(&w);
    digadd::mark(&file, true);
    digadd::mark(&file, true);
    assert_eq!(
        fs::read_to_string(&file)
            .unwrap()
            .matches("Dig: queued")
            .count(),
        1
    );
    digadd::mark(&file, false);
    assert_eq!(fs::read_to_string(&file).unwrap(), TOPIC);
}
