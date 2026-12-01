use proptest::prelude::*;
use serde_json::{json, Value};
use testkit::Whole;

use super::Got;
use crate::answer::Batch;
use crate::picture::Picture;
use crate::read::node::Node;

const NUMBERS: [u64; 2] = [7, 8];

fn answer() -> Value {
    let node = |number: u64| {
        let mut node: Value = serde_json::from_str(include_str!("node.json")).expect("the node");
        node["number"] = json!(number);
        node
    };
    json!({"data": {"repository": {
        "defaultBranchRef": {"name": "main"},
        "pr7": node(7),
        "pr8": node(8),
    }}})
}

struct Read {
    main: String,
    pictures: Vec<(u64, Picture)>,
    cut: Vec<u64>,
}

fn read(text: &str) -> Option<Read> {
    let batch = Batch::read(text).ok()?;
    let mut got = Got::default();
    let mut pictures = Vec::new();
    for number in NUMBERS {
        if let Some(pull) = got.pull(number, batch.node(number)) {
            let picture = Node::of("acme/orders", "me", &pull).picture().0;
            pictures.push((number, picture));
        }
    }
    Some(Read {
        main: batch.main().into(),
        pictures,
        cut: got.cut.iter().map(|(number, _)| *number).collect(),
    })
}

fn whole() -> Whole {
    Whole::of(answer())
}

proptest! {
    #[test]
    fn broken_batches_are_an_error_or_cut_or_the_whole_read(text in whole().broken()) {
        let truth = read(whole().text()).expect("the whole batch");
        if let Some(read) = read(&text) {
            prop_assert_eq!(&read.main, &truth.main, "{}", text);
            for (number, picture) in &truth.pictures {
                let same = read.pictures.iter().any(|(at, one)| at == number && one == picture);
                prop_assert!(read.cut.contains(number) || same, "PR {} from {}", number, text);
            }
        }
    }
}

#[test]
fn a_batch_with_no_pr_key_is_cut_not_gone() {
    let mut cut = answer();
    cut["data"]["repository"]
        .as_object_mut()
        .expect("the repository")
        .remove("pr7");
    let read = read(&cut.to_string()).expect("a batch");
    assert_eq!(read.cut, [7]);
}

#[test]
fn a_batch_with_no_default_branch_key_is_an_error() {
    let mut cut = answer();
    cut["data"]["repository"]
        .as_object_mut()
        .expect("the repository")
        .remove("defaultBranchRef");
    assert!(Batch::read(&cut.to_string()).is_err());
}

#[test]
fn a_null_pr_is_skipped() {
    let mut gone = answer();
    gone["data"]["repository"]["pr7"] = Value::Null;
    let read = read(&gone.to_string()).expect("a batch");
    assert_eq!(read.cut, Vec::<u64>::new());
    assert_eq!(read.pictures.len(), 1);
}
