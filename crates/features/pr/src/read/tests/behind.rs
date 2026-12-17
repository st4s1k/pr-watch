use std::time::Duration;

use prw_core::githost::{Compared, Keyed, MockGitHost};
use prw_core::HostError;
use prw_types::settings::Repo;

use super::{Ask, Behind};
use crate::picture::Picture;

fn orders() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn yours(number: u64, base: &str) -> Picture {
    Picture {
        key: format!("orders#{number}"),
        mine: true,
        base: base.into(),
        head: format!("000000{number}").parse().ok(),
        ..Picture::default()
    }
}

fn filled(host: &MockGitHost, pictures: Vec<Picture>) -> Vec<Picture> {
    let repo = orders();
    let mut ask = Ask::new(host, &repo, Duration::from_secs(30));
    let mut behind = Behind::of(pictures);
    behind.fill_tips(None, &mut ask);
    behind.into_pictures()
}

fn tips(host: &mut MockGitHost, tip: Result<Option<&'static str>, ()>) {
    host.expect_branch_tips().returning(move |_, names, _| {
        Ok(names
            .iter()
            .map(|name| Keyed {
                key: name.clone(),
                result: tip
                    .map(|sha| sha.map(|sha| sha.parse().unwrap()))
                    .map_err(|()| cut()),
            })
            .collect())
    });
}

fn cut() -> HostError {
    HostError::Garbled {
        what: String::new(),
        why: serde_json::from_str::<u8>("").expect_err("a cut answer"),
    }
}

fn base_facts(host: &MockGitHost) -> Picture {
    filled(host, vec![yours(7, "main")]).remove(0)
}

fn facts(picture: Picture) -> (String, u32, String) {
    (
        picture.tip.map(|sha| sha.to_string()).unwrap_or_default(),
        picture.behind_by,
        picture
            .forked
            .map(|sha| sha.to_string())
            .unwrap_or_default(),
    )
}

fn only_the_tip(picture: Picture) {
    assert_eq!(facts(picture), ("aaaa111".into(), 0, String::new()));
}

#[test]
fn a_cut_compare_keeps_the_tip_and_leaves_the_counts_unread() {
    let mut host = MockGitHost::new();
    tips(&mut host, Ok(Some("aaaa1111234")));
    host.expect_behind().returning(|_, _, _, _| Err(cut()));
    only_the_tip(base_facts(&host));
}

#[test]
fn a_failed_compare_keeps_the_tip_and_leaves_the_counts_unread() {
    let mut host = MockGitHost::new();
    tips(&mut host, Ok(Some("aaaa1111234")));
    host.expect_behind()
        .returning(|_, _, _, _| Err(HostError::TimedOut));
    only_the_tip(base_facts(&host));
}

#[test]
fn a_cut_tip_leaves_the_base_facts_unread() {
    let mut host = MockGitHost::new();
    tips(&mut host, Err(()));
    assert_eq!(facts(base_facts(&host)), (String::new(), 0, String::new()));
}

#[test]
fn the_tips_of_all_pictures_come_from_one_read() {
    let mut host = MockGitHost::new();
    host.expect_branch_tips()
        .withf(|_, names, _| names == ["main", "develop"])
        .times(1)
        .returning(|_, names, _| {
            Ok(names
                .iter()
                .map(|name| Keyed {
                    key: name.clone(),
                    result: Ok(Some("aaaa1111234".parse().unwrap())),
                })
                .collect())
        });
    host.expect_behind().times(3).returning(|_, _, _, _| {
        Ok(Compared {
            behind: 2,
            base: "abcdef1234".parse().unwrap(),
        })
    });
    let pictures = filled(
        &host,
        vec![yours(7, "main"), yours(8, "main"), yours(9, "develop")],
    );
    let read: Vec<(String, u32, String)> = pictures.into_iter().map(facts).collect();
    let behind = ("aaaa111".to_string(), 2, "abcdef1".to_string());
    assert_eq!(read, [behind.clone(), behind.clone(), behind]);
}

#[test]
fn independent_behind_compares_run_in_parallel() {
    use std::collections::HashSet;
    use std::sync::{Arc, Mutex};

    let threads = Arc::new(Mutex::new(HashSet::new()));
    let threads_in = Arc::clone(&threads);
    let mut host = MockGitHost::new();
    tips(&mut host, Ok(Some("aaaa1111234")));
    host.expect_behind().times(2).returning(move |_, _, _, _| {
        threads_in
            .lock()
            .unwrap()
            .insert(std::thread::current().id());
        Ok(Compared {
            behind: 3,
            base: "abcdef1234".parse().unwrap(),
        })
    });
    let pictures = filled(&host, vec![yours(7, "main"), yours(8, "main")]);
    assert_eq!(threads.lock().unwrap().len(), 2);
    assert_eq!(pictures[0].behind_by, 3);
    assert_eq!(pictures[1].behind_by, 3);

    let barrier = Arc::new(std::sync::Barrier::new(2));
    let barrier_in = Arc::clone(&barrier);
    let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let active_in = Arc::clone(&active);
    let peak = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let peak_in = Arc::clone(&peak);
    let repo = orders();
    let mut ask = Ask::new(&host, &repo, Duration::from_secs(30));
    let items = vec![("a".to_string(), 1u32), ("b".to_string(), 2u32)];
    let results = ask.timed_many(&items, move |_, _, item, _| {
        let now = active_in.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        peak_in.fetch_max(now, std::sync::atomic::Ordering::SeqCst);
        barrier_in.wait();
        active_in.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        Ok(*item)
    });
    assert_eq!(peak.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(
        results.into_iter().map(Result::unwrap).collect::<Vec<_>>(),
        vec![1, 2]
    );
}

#[test]
fn only_the_pr_below_gives_its_head_as_the_base_tip() {
    let on = |number, branch: &str, base: &str| Picture {
        branch: branch.into(),
        main: "main".into(),
        ..yours(number, base)
    };
    let behind = Behind::of(vec![
        on(1, "ORD-1", "main"),
        on(2, "ORD-2", "ORD-1"),
        on(3, "main", "production"),
    ]);
    let number = |at: usize| {
        behind
            .sibling_tip(&behind.pictures[at])
            .map(|(_, number)| number.get())
    };
    assert_eq!(number(1), Some(1));
    assert_eq!(number(0), None, "a release PR main -> production");
}
