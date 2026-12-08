use proptest::prelude::*;
use prw_types::PrNumber;
use serde_json::{json, Value};
use testkit::Whole;

use super::PrAnswer;

const NUMBERS: [u64; 2] = [7, 8];

fn answer() -> Value {
    let node = |number: u64| {
        let mut node = Whole::pr();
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
    prs: Vec<(u64, String)>,
    cut: Vec<u64>,
}

fn read(text: &str) -> Option<Read> {
    let numbers: Vec<PrNumber> = NUMBERS.into_iter().map(PrNumber::new).collect();
    let batch = PrAnswer::read(text).ok()?.batch(&numbers);
    let mut read = Read {
        main: batch.main,
        prs: Vec::new(),
        cut: Vec::new(),
    };
    for pr in batch.prs {
        match pr.result {
            Ok(Some(one)) => read.prs.push((pr.key.get(), format!("{one:?}"))),
            Ok(None) => {}
            Err(_) => read.cut.push(pr.key.get()),
        }
    }
    Some(read)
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
            for (number, pr) in &truth.prs {
                let same = read.prs.iter().any(|(at, one)| at == number && one == pr);
                prop_assert!(read.cut.contains(number) || same, "PR {} from {}", number, text);
            }
        }
    }
}

#[test]
fn a_batch_with_no_default_branch_key_is_an_error() {
    let mut cut = answer();
    cut["data"]["repository"]
        .as_object_mut()
        .expect("the repository")
        .remove("defaultBranchRef");
    assert!(PrAnswer::read(&cut.to_string()).is_err());
}
