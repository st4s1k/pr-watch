use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use prw_dev::ship::rebase::{Rebase, RebaseWorld};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const FIX: &str = "/w/pr-watch-work/fix";
const DEV: &str = "/w/pr-watch-work/dev";

#[derive(Default)]
struct Made {
    steps: Vec<String>,
    said: Vec<String>,
    slept: Vec<u64>,
    tasks: Vec<String>,
    moved: bool,
    rebases: Vec<bool>,
    sessions: Vec<End>,
    at: HashMap<PathBuf, String>,
}

fn end(result: &str) -> End {
    End {
        result: result.into(),
        answer: "/t/sessions/a.txt".into(),
        limited: false,
        offline: false,
        cutoff: prw_dev::session::end::Cutoff::default(),
        limit_wait: LimitWait::none(),
        model: "opus".into(),
        stopped: false,
        ..End::default()
    }
}

fn offline() -> End {
    End {
        offline: true,
        ..end("")
    }
}

impl RebaseWorld for Made {
    fn fix_name(&mut self) -> String {
        "../pr-watch-work/fix".into()
    }
    fn fix_dir(&mut self) -> PathBuf {
        PathBuf::from(FIX)
    }
    fn fetch(&mut self) {
        self.steps.push("fetch".into());
    }
    fn is_ancestor(&mut self, _a: &str, b: &str) -> bool {
        !self.moved || b.ends_with('\'') || b == "settled"
    }
    fn merge_base(&mut self, _a: &str, _b: &str) -> String {
        "fork".into()
    }
    fn resolve(&mut self, name: &str) -> String {
        name.into()
    }
    fn head(&mut self, dir: &Path) -> String {
        self.at.get(dir).cloned().unwrap_or_default()
    }
    fn checkout(&mut self, dir: &Path, sha: &str) -> bool {
        self.steps.push(format!("checkout {} {sha}", dir.display()));
        self.at.insert(dir.to_path_buf(), sha.into());
        true
    }
    fn fix_tree(&mut self, sha: &str) -> bool {
        self.steps.push(format!("fix tree {sha}"));
        self.at.insert(PathBuf::from(FIX), sha.into());
        true
    }
    fn rebase(&mut self, dir: &Path, sha: &str, onto: &str, from: &str) -> bool {
        self.steps.push(format!(
            "rebase {} {sha} onto {onto} from {from}",
            dir.display()
        ));
        let went = if self.rebases.is_empty() {
            true
        } else {
            self.rebases.remove(0)
        };
        self.at.insert(
            dir.to_path_buf(),
            if went { format!("{sha}'") } else { sha.into() },
        );
        went
    }
    fn conflicts(&mut self, _dir: &Path) -> Vec<String> {
        vec!["CHANGELOG.md".into(), "app/x.py".into()]
    }
    fn abort(&mut self, dir: &Path) {
        self.steps.push(format!("abort {}", dir.display()));
    }
    fn session(&mut self, task: &str, label: &str) -> End {
        self.steps.push(format!("session {label}"));
        self.tasks.push(task.into());
        if self.sessions.is_empty() {
            end("")
        } else {
            self.sessions.remove(0)
        }
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
    fn sleep(&mut self, seconds: u64) {
        self.slept.push(seconds);
    }
}

fn clash(result: &str) -> Made {
    Made {
        moved: true,
        rebases: vec![false, false],
        sessions: vec![end(result)],
        ..Made::default()
    }
}

#[test]
fn gits_rebase_goes_with_no_session() {
    let mut w = Made::default();
    assert_eq!(
        Rebase::replay(&mut w, Path::new(DEV), "item", "shipped0", "base0"),
        "item'"
    );
    assert_eq!(
        w.steps,
        [format!("rebase {DEV} item onto shipped0 from base0")]
    );
    assert!(w.said.is_empty(), "{:?}", w.said);
}

#[test]
fn a_clash_gets_one_session_in_the_fix_folder_then_is_checked_out() {
    let mut w = clash("READY settled rebase");
    assert_eq!(
        Rebase::replay(&mut w, Path::new(DEV), "item", "shipped0", "base0"),
        "settled"
    );
    let steps = [
        format!("rebase {DEV} item onto shipped0 from base0"),
        format!("abort {DEV}"),
        "fix tree item".to_string(),
        format!("rebase {FIX} item onto shipped0 from base0"),
        "session rebase".to_string(),
        format!("checkout {DEV} settled"),
    ];
    assert_eq!(w.steps, steps);
    assert_eq!(
        w.said,
        ["  item clashes with main (CHANGELOG.md app/x.py): a short session settles it"]
    );
    assert_eq!(
        w.tasks,
        [Rebase::prompt(
            "item",
            "shipped0",
            "base0",
            "../pr-watch-work/fix"
        )]
    );
}

#[test]
fn no_from_takes_the_fork_for_the_session() {
    let mut w = Made {
        moved: false,
        ..clash("READY settled rebase")
    };
    Rebase::replay(
        &mut w,
        Path::new("/w/pr-watch-work/ship"),
        "item",
        "origin/main",
        "",
    );
    assert_eq!(
        w.steps[0],
        "rebase /w/pr-watch-work/ship item onto origin/main from "
    );
    assert_eq!(
        w.steps[3],
        format!("rebase {FIX} item onto origin/main from fork")
    );
}

#[test]
fn an_answer_not_on_main_or_none_is_given_up() {
    for result in [
        "READY elsewhere rebase",
        "FAILED rebase · both sides rewrote it",
        "",
    ] {
        let mut w = clash(result);
        assert_eq!(
            Rebase::replay(&mut w, Path::new(DEV), "item", "shipped0", "base0"),
            "",
            "{result}"
        );
        assert_eq!(
            w.steps[w.steps.len() - 2..],
            ["session rebase".to_string(), format!("abort {FIX}")],
            "{result}"
        );
    }
}

#[test]
fn a_dropped_network_tries_again_and_the_waits_double_to_an_hour() {
    let mut w = Made {
        rebases: vec![false; 9],
        sessions: vec![offline(); 8],
        ..Made::default()
    };
    assert_eq!(Rebase::fix(&mut w, "item", "shipped0", "base0"), "");
    assert_eq!(w.slept, [300, 600, 1200, 2400, 3600, 3600, 3600, 3600]);
    assert_eq!(w.steps.iter().filter(|step| *step == "fetch").count(), 8);
    assert_eq!(
        w.said[1],
        "  the network or the API is down: the rebase again in 5 min"
    );
    assert_eq!(
        w.said[3],
        "  the network or the API is down: the rebase again in 10 min"
    );
    let mut w = Made {
        rebases: vec![false, false],
        sessions: vec![offline(); 2],
        ..Made::default()
    };
    assert_eq!(Rebase::fix(&mut w, "item", "shipped0", "base0"), "item'");
    assert_eq!(w.slept, [300, 600]);
}

#[test]
fn a_failed_login_tries_again_at_once() {
    let mut w = Made {
        rebases: vec![false],
        sessions: vec![End {
            cutoff: prw_dev::session::end::Cutoff {
                login: true,
                ..Default::default()
            },
            ..end("")
        }],
        ..Made::default()
    };
    assert_eq!(Rebase::fix(&mut w, "item", "shipped0", "base0"), "item'");
    assert!(w.slept.is_empty(), "{:?}", w.slept);
    assert_eq!(
        w.said[1],
        "  the login failed: the rebase again once it works"
    );
}

#[test]
fn the_task_is_nodes_word_for_word() {
    let nodes = include_str!("ship/rebase-prompt.txt");
    assert_eq!(
        Rebase::prompt("abc", "origin/main", "fork", "../pr-watch-work/bugfix"),
        nodes
    );
    assert!(
        nodes.contains("Run no tests at all") && nodes.ends_with("or FAILED rebase · <why>."),
        "{nodes}"
    );
}

#[test]
fn a_session_that_waits_for_a_source_gives_the_rebase_up_at_once_and_never_waits_in_its_loop() {
    let mut w = Made {
        rebases: vec![false],
        sessions: vec![End::waits_for_source()],
        ..Made::default()
    };
    assert_eq!(Rebase::fix(&mut w, "item", "shipped0", "base0"), "");
    assert!(
        w.slept.is_empty() && w.steps.iter().all(|step| step != "fetch"),
        "{:?} {:?}",
        w.slept,
        w.steps
    );
    assert_eq!(w.steps.last().unwrap(), &format!("abort {FIX}"));
    assert_eq!(w.said.len(), 1, "{:?}", w.said);
}

#[test]
fn a_session_with_a_result_line_is_not_tried_again() {
    let mut w = Made {
        rebases: vec![false; 3],
        sessions: vec![End {
            offline: true,
            ..end("FAILED rebase · the network item has no commit")
        }],
        ..Made::default()
    };
    assert_eq!(Rebase::fix(&mut w, "item", "shipped0", "base0"), "");
    assert!(w.slept.is_empty(), "{:?}", w.slept);
}
