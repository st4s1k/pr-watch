use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::cmds::sonarissues::Issue;
use prw_dev::testsjob::item::Item;
use prw_dev::testsjob::sonarlook::{FalsePositive, Scan, Seen, SonarLook, SonarWorld};
use prw_dev::testsjob::JobWorld;
use prw_dev::Error;

const AT: &str = "2026-10-07 14:41";

fn issue(key: &str, rule: &str, file: &str, line: u64) -> Issue {
    let quality = if rule.ends_with("S2") {
        "SECURITY"
    } else {
        "RELIABILITY"
    };
    Issue {
        key: key.into(),
        rule: rule.into(),
        file: file.into(),
        line,
        message: format!("m {key}"),
        hash: "h".into(),
        quality: quality.into(),
    }
}

struct Made {
    head: String,
    seen: Result<Option<Seen>, String>,
    scan: Scan,
    issues: Result<Vec<Issue>, String>,
    messages: Vec<String>,
    refuse: Vec<&'static str>,
    no_mark: bool,
    scans: usize,
    saved: Option<Seen>,
    added: Vec<(String, String, String)>,
    marked: Vec<(String, String)>,
    said: Vec<String>,
    line: String,
}

fn made(seen: Option<&[&str]>, issues: Vec<Issue>) -> Made {
    let seen = seen.map(|keys| Seen {
        keys: keys.iter().map(std::string::ToString::to_string).collect(),
        commit: "old".into(),
        at: "2026-10-01 10:00".into(),
    });
    Made {
        head: "new".into(),
        seen: Ok(seen),
        scan: Scan::default(),
        issues: Ok(issues),
        messages: vec![],
        refuse: vec![],
        no_mark: false,
        scans: 0,
        saved: None,
        added: vec![],
        marked: vec![],
        said: vec![],
        line: String::new(),
    }
}

impl JobWorld for Made {
    fn now(&mut self) -> Zoned {
        date(2026, 10, 7)
            .at(14, 41, 5, 0)
            .to_zoned(TimeZone::system())
            .unwrap()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String) {
        if self.refuse.contains(&lane) {
            return (false, "not queued: refused".to_string());
        }
        self.added
            .push((item.name.clone(), lane.to_string(), item.text.clone()));
        (true, format!("{lane} place 1 of 1"))
    }
}

impl SonarWorld for Made {
    fn main_commit(&mut self) -> String {
        self.head.clone()
    }
    fn seen(&mut self) -> Result<Option<Seen>, Error> {
        self.seen.clone().map_err(Error::Unread)
    }
    fn save_seen(&mut self, seen: &Seen) {
        self.saved = Some(seen.clone());
    }
    fn scan(&mut self) -> Scan {
        self.scans += 1;
        std::mem::take(&mut self.scan)
    }
    fn issues(&mut self) -> Result<Vec<Issue>, Error> {
        self.issues.clone().map_err(Error::Failed)
    }
    fn maintainability(&mut self) -> Result<u64, Error> {
        Ok(5)
    }
    fn messages(&mut self, from: &str, to: &str) -> Vec<String> {
        assert_eq!((from, to), ("old", "new"));
        self.messages.clone()
    }
    fn mark_false(&mut self, key: &str, why: &str) -> Result<(), Error> {
        if self.no_mark {
            return Err(Error::Failed(
                "sonar api post /api/issues/do_transition failed: Insufficient privileges\nmore"
                    .to_string(),
            ));
        }
        self.marked.push((key.to_string(), why.to_string()));
        Ok(())
    }
    fn sonar_line(&mut self, text: &str) {
        self.line = text.to_string();
    }
}

fn keys(seen: Option<&Seen>) -> Vec<&str> {
    seen.map_or(vec![], |seen| {
        seen.keys.iter().map(String::as_str).collect()
    })
}

#[test]
fn the_first_scan_sets_the_baseline_and_queues_nothing() {
    let mut w = made(
        None,
        vec![
            issue("k1", "ts:S1", "dev/a.ts", 7),
            issue("k2", "ts:S2", "crates/x.rs", 1),
        ],
    );
    SonarLook::run(&mut w, "v1.2.3");
    assert_eq!(
        w.saved,
        Some(Seen {
            keys: vec!["k1".into(), "k2".into()],
            commit: "new".into(),
            at: AT.into()
        })
    );
    assert_eq!(
        (w.said.clone(), w.line.as_str(), w.added.len()),
        (
            vec!["sonar: baseline set, 2 issues".to_string()],
            "baseline set, 5 maintainability",
            0
        )
    );

    let mut same = made(Some(&["k1"]), vec![issue("k9", "ts:S1", "dev/a.ts", 7)]);
    same.head = "old".into();
    SonarLook::run(&mut same, "v1.2.3");
    assert_eq!(
        (
            same.scans,
            same.saved.is_none(),
            same.said.len(),
            same.line.as_str()
        ),
        (0, true, 0, "")
    );
}

#[test]
fn a_seen_file_that_is_not_read_stops_the_look() {
    let mut w = made(
        None,
        vec![
            issue("k1", "ts:S1", "dev/a.ts", 7),
            issue("k2", "ts:S2", "crates/x.rs", 1),
        ],
    );
    w.seen = Err("sonar-seen.json does not parse".into());
    SonarLook::run(&mut w, "v1.2.3");
    assert_eq!(
        w.said,
        ["sonar: not looked, sonar-seen.json does not parse: fix or delete the file"]
    );
    assert_eq!(w.line, "seen file unread");
    assert_eq!((w.scans, w.saved, w.added), (0, None, vec![]));
}

#[test]
fn a_key_is_queued_once_one_item_per_lane() {
    let open = vec![
        issue("k1", "ts:S1", "dev/a.ts", 3),
        issue("k2", "ts:S2", "dev/a.ts", 1),
        issue("k3", "ts:S1", "crates/x.rs", 2),
        issue("k4", "ts:S1", "dev/specs/a.html", 1),
        issue("k5", "ts:S3", "dev/b.ts", 9),
    ];
    let mut w = made(Some(&["k1"]), open.clone());
    SonarLook::run(&mut w, "v1.2.3");
    let names: Vec<(&str, &str)> = w
        .added
        .iter()
        .map(|(name, lane, _)| (name.as_str(), lane.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("sonar-v1-2-3-bugs", "bugs"),
            ("sonar-v1-2-3-tools", "tools")
        ]
    );
    assert_eq!(w.added[1].2, "**SonarQube: 2 new findings on v1.2.3.** *(S · bug)* Found by SonarQube's scan of release v1.2.3 (2026-10-07 14:41). Fix the code so each issue is gone for the right reason; never a NOSONAR or a won't-fix.\n\n**dev/a.ts**\n- ts:S2, line 1, security: m k2\n\n**dev/b.ts**\n- ts:S3, line 9, reliability: m k5\n");
    assert!(w.added[0]
        .2
        .starts_with("**SonarQube: 1 new finding on v1.2.3.** *(S · bug)*"));
    assert_eq!(
        w.said,
        [
            "  sonar v1.2.3: bugs: 1 findings: bugs place 1 of 1",
            "  sonar v1.2.3: tools: 2 findings: tools place 1 of 1"
        ]
    );
    assert_eq!(keys(w.saved.as_ref()), ["k1", "k4", "k3", "k2", "k5"]);
    assert_eq!(
        (w.saved.as_ref().unwrap().commit.as_str(), w.line.as_str()),
        ("new", "3 new queued, 5 maintainability")
    );

    let mut refused = made(Some(&["k1"]), open);
    refused.refuse = vec!["tools"];
    SonarLook::run(&mut refused, "v1.2.3");
    assert_eq!(keys(refused.saved.as_ref()), ["k1", "k4", "k3"]);
    assert_eq!(refused.line, "1 new queued, 5 maintainability");
    assert_eq!(
        (
            SonarLook::lane_of("dev/a.ts"),
            SonarLook::lane_of("crates/x.rs"),
            SonarLook::skipped("dev/mockups/a.html"),
            SonarLook::skipped("dev/a.ts")
        ),
        ("tools", "bugs", true, false)
    );
    let one = SonarLook::item(&[issue("k1", "ts:S1", "a.ts", 3)], "v1.2.3", AT, "bugs");
    assert_eq!(
        (one.name.as_str(), one.title.as_str()),
        ("sonar-v1-2-3-bugs", "SonarQube: 1 new finding on v1.2.3.")
    );
}

#[test]
fn a_false_positive_is_marked_and_not_queued() {
    let message = "A title\n\nWords.\nSonar false positive: ts:S1 dev/a.ts:7, the line is node's old call\n\nSonar: 0 fixed\n".to_string();
    let named = FalsePositive::all(std::slice::from_ref(&message));
    assert_eq!(
        named,
        [FalsePositive {
            rule: "ts:S1".into(),
            file: "dev/a.ts".into(),
            line: 7,
            why: "the line is node's old call".into()
        }]
    );
    let open = vec![
        issue("k2", "ts:S1", "dev/a.ts", 9),
        issue("k3", "ts:S2", "dev/a.ts", 7),
    ];
    assert_eq!(named[0].match_of(&open).map(|i| i.key.as_str()), Some("k2"));
    let two = vec![
        issue("k2", "ts:S1", "dev/a.ts", 9),
        issue("k4", "ts:S1", "dev/a.ts", 7),
        issue("k5", "ts:S1", "dev/a.ts", 2),
    ];
    assert_eq!(named[0].match_of(&two).map(|i| i.key.as_str()), Some("k4"));
    assert!(named[0]
        .match_of(&[two[0].clone(), two[2].clone()])
        .is_none());

    let mut w = made(Some(&[]), open.clone());
    w.messages = vec![message.clone()];
    SonarLook::run(&mut w, "v1.2.3");
    assert_eq!(
        w.marked,
        [("k2".to_string(), "the line is node's old call".to_string())]
    );
    assert_eq!(
        w.said,
        [
            "  sonar v1.2.3: k2: false positive, the line is node's old call",
            "  sonar v1.2.3: tools: 1 findings: tools place 1 of 1"
        ]
    );
    assert!(!w.added[0].2.contains("ts:S1") && w.added[0].2.contains("ts:S2"));
    assert_eq!(keys(w.saved.as_ref()), ["k2", "k3"]);

    let mut w = made(Some(&[]), open);
    (w.messages, w.no_mark) = (vec![message], true);
    SonarLook::run(&mut w, "v1.2.3");
    assert_eq!(w.said[0], "  sonar v1.2.3: k2: not marked, sonar api post /api/issues/do_transition failed: Insufficient privileges");
    assert!(w.added[0].2.contains("ts:S1"));
}

#[test]
fn docker_down_is_a_line_and_no_stop() {
    let look = |scan: Scan| {
        let mut w = made(Some(&[]), vec![issue("k1", "ts:S1", "dev/a.ts", 7)]);
        w.scan = scan;
        SonarLook::run(&mut w, "v1.2.3");
        assert!(w.saved.is_none() && w.added.is_empty());
        (w.said, w.line)
    };
    let skipped = |why: &str| Scan {
        skipped: Some(why.to_string()),
        ..Scan::default()
    };
    assert_eq!(
        look(skipped("Docker not running")),
        (
            vec!["sonar: skipped, Docker not running".to_string()],
            "skipped, Docker down".to_string()
        )
    );
    assert_eq!(
        look(skipped("SonarQube did not come up")).1,
        "skipped, SonarQube down"
    );
    let failed = Scan {
        failed: Some("ERROR no token\nmore".into()),
        note: Some("sonar: started its stopped container".into()),
        ..Scan::default()
    };
    assert_eq!(
        look(failed),
        (
            vec![
                "sonar: started its stopped container".to_string(),
                "sonar: failed, ERROR no token".to_string()
            ],
            "scan failed".to_string()
        )
    );

    let mut w = made(Some(&[]), vec![]);
    w.issues = Err("sonar api get /api/issues/search failed: connection refused\nmore".into());
    SonarLook::run(&mut w, "v1.2.3");
    assert_eq!(
        (w.said.clone(), w.line.as_str(), w.saved.is_none()),
        (
            vec![
                "sonar: failed, sonar api get /api/issues/search failed: connection refused"
                    .to_string()
            ],
            "scan failed",
            true
        )
    );
}
