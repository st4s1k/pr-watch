// The tests job's two looks after a run, on a made-up world: SonarQube's (src/testsjob/sonarlook.rs) and the bundled files'
// (vendor.rs). The first scan sets the baseline and queues nothing, a key is queued once with one item per lane, a false
// positive a build named is marked and not queued, Docker down is a line and no stop, and a hole in a bundled file is one bug
// item. They were runner/ts/tests/sonar.test.mjs and vendored.test.mjs. No server, no Docker and no OSV-Scanner is asked.
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::cmds::sonarcheck::Issue;
use prw_dev::testsjob::item::Item;
use prw_dev::testsjob::sonarlook::{FalsePositive, Scan, Seen, SonarLook, SonarWorld};
use prw_dev::testsjob::vendor::{Hole, Osv, VendorLook, VendorWorld, Vendored};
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

/// Main's head, what was seen, the scan's end, the open issues, the commit messages, what queue-add and the server refuse, the
/// bundled files and OSV-Scanner's answer; and what the look did
struct Made {
    head: String,
    seen: Option<Seen>,
    scan: Scan,
    issues: Result<Vec<Issue>, String>,
    messages: Vec<String>,
    refuse: Vec<&'static str>,
    no_mark: bool,
    vendor: Result<(Vec<Vendored>, Vec<String>), String>,
    osv: Option<Osv>,
    scans: usize,
    saved: Option<Seen>,
    added: Vec<(String, String, String)>,
    marked: Vec<(String, String)>,
    said: Vec<String>,
    line: String,
}

fn made(seen: Option<&[&str]>, issues: Vec<Issue>) -> Made {
    let seen = seen.map(|keys| Seen {
        keys: keys.iter().map(|k| k.to_string()).collect(),
        commit: "old".into(),
        at: "2026-10-01 10:00".into(),
    });
    Made {
        head: "new".into(),
        seen,
        scan: Scan::default(),
        issues: Ok(issues),
        messages: vec![],
        refuse: vec![],
        no_mark: false,
        vendor: Ok((vec![], vec![])),
        osv: None,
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
    fn seen(&mut self) -> Option<Seen> {
        self.seen.clone()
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

impl VendorWorld for Made {
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), Error> {
        self.vendor.clone().map_err(Error::Failed)
    }
    fn osv(&mut self, lock: &str) -> Osv {
        assert!(lock.contains("\"node_modules/htmx.org\""), "{lock}");
        self.osv.take().unwrap_or(Osv::Missing)
    }
}

fn keys(seen: &Option<Seen>) -> Vec<&str> {
    seen.as_ref().map_or(vec![], |seen| {
        seen.keys.iter().map(String::as_str).collect()
    })
}

// sonar.test.mjs: what is open at the first scan is never queued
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
    same.head = "old".into(); // the same main: a nightly run is not scanned again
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

// sonar.test.mjs: one item per lane, grouped by file; the accepted pages and mockups never queue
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
    assert_eq!(keys(&w.saved), ["k1", "k4", "k3", "k2", "k5"]); // the skipped page too: never asked again
    assert_eq!(
        (w.saved.as_ref().unwrap().commit.as_str(), w.line.as_str()),
        ("new", "3 new queued, 5 maintainability")
    );

    let mut refused = made(Some(&["k1"]), open);
    refused.refuse = vec!["tools"];
    SonarLook::run(&mut refused, "v1.2.3");
    assert_eq!(keys(&refused.saved), ["k1", "k4", "k3"]); // a refused one is tried at the next scan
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

// sonar.test.mjs: "Sonar false positive: <rule> <file>:<line>, <why>" in a commit message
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
    ]; // a later item moved the line
    assert_eq!(named[0].match_of(&open).map(|i| i.key.as_str()), Some("k2")); // the one issue of that rule in that file
    let two = vec![
        issue("k2", "ts:S1", "dev/a.ts", 9),
        issue("k4", "ts:S1", "dev/a.ts", 7),
        issue("k5", "ts:S1", "dev/a.ts", 2),
    ];
    assert_eq!(named[0].match_of(&two).map(|i| i.key.as_str()), Some("k4")); // the same line first
    assert!(named[0]
        .match_of(&[two[0].clone(), two[2].clone()])
        .is_none()); // two of the rule, neither on the line: none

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
    assert_eq!(keys(&w.saved), ["k2", "k3"]);

    let mut w = made(Some(&[]), open);
    (w.messages, w.no_mark) = (vec![message], true);
    SonarLook::run(&mut w, "v1.2.3");
    assert_eq!(w.said[0], "  sonar v1.2.3: k2: not marked, sonar api post /api/issues/do_transition failed: Insufficient privileges");
    assert!(w.added[0].2.contains("ts:S1")); // refused: queued as before
}

// sonar.test.mjs: a scan that cannot run is a line, never a failure of the tests job
#[test]
fn docker_down_is_a_line_and_no_stop() {
    let look = |scan: Scan| {
        let mut w = made(Some(&[]), vec![issue("k1", "ts:S1", "dev/a.ts", 7)]);
        w.scan = scan;
        SonarLook::run(&mut w, "v1.2.3");
        assert!(w.saved.is_none() && w.added.is_empty()); // the next release scans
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

// vendored.test.mjs
#[test]
fn a_hole_in_a_bundled_file_is_one_bug_item() {
    let listed = vec![Vendored {
        file: "htmx.min.js".into(),
        package: "htmx.org".into(),
        version: "1.9.0".into(),
    }];
    let files: Vec<String> = ["htmx.min.js", "extra.js", "LICENSE-htmx", "VENDORED.json"]
        .iter()
        .map(|f| f.to_string())
        .collect();
    assert_eq!(Vendored::unlisted(&files, &listed), ["extra.js"]); // licence files are not code
    assert_eq!(Vendored::lock_of(&listed), "{\n \"lockfileVersion\": 3,\n \"packages\": {\n  \"node_modules/htmx.org\": {\n   \"version\": \"1.9.0\"\n  }\n }\n}");
    let answer = r#"{"results":[{"packages":[{"package":{"name":"htmx.org","version":"1.9.0"},"vulnerabilities":[{"id":"GHSA-x","summary":"XSS in x.","affected":[{"ranges":[{"events":[{"introduced":"0"},{"fixed":"1.9.9"}]}]}]},{"id":"GHSA-y"}]}]}]}"#;
    let holes = Hole::all_of(answer).unwrap();
    assert_eq!(
        (
            holes.len(),
            holes[1].fixed.as_str(),
            holes[1].summary.as_str()
        ),
        (2, "none yet", "")
    );

    let mut w = made(None, vec![]);
    (w.vendor, w.osv) = (
        Ok((listed.clone(), files.clone())),
        Some(Osv::Json(answer.to_string())),
    );
    VendorLook::run(&mut w, "v1.2.3");
    assert_eq!(
        w.said,
        [
            "osv v1.2.3: not in dashboard/vendor/VENDORED.json: extra.js",
            "  osv v1.2.3: htmx.org 1.9.0 GHSA-x: bugs place 1 of 1",
            "  osv v1.2.3: htmx.org 1.9.0 GHSA-y: bugs place 1 of 1"
        ]
    );
    assert_eq!(
        (w.added[0].0.as_str(), w.added[0].1.as_str()),
        ("osv-htmx-org-1-9-0-GHSA-x", "bugs")
    );
    assert_eq!(w.added[0].2, "**htmx.org 1.9.0 has a known security hole (GHSA-x).** *(S · bug)* Found by the tests job on release v1.2.3: OSV-Scanner on dashboard/vendor/. XSS in x. Fixed in 1.9.9. Replace the bundled file and its line in dashboard/vendor/VENDORED.json.\n");

    let look = |vendor: Result<(Vec<Vendored>, Vec<String>), String>, osv: Option<Osv>| {
        let mut w = made(None, vec![]);
        (w.vendor, w.osv) = (vendor, osv);
        VendorLook::run(&mut w, "v1.2.3");
        assert!(w.added.is_empty());
        w.said
    };
    let there = || Ok((listed.clone(), vec!["htmx.min.js".to_string()]));
    assert_eq!(
        look(there(), None),
        ["osv v1.2.3: OSV-Scanner is not installed, vendor files not checked"]
    );
    assert_eq!(
        look(there(), Some(Osv::Failed("exit 127".into()))),
        ["osv v1.2.3: failed, exit 127"]
    );
    assert_eq!(look(there(), Some(Osv::Json("no json".into()))).len(), 1); // an answer that does not read: one line
    assert_eq!(
        look(Err("VENDORED.json: not read\nmore".into()), None),
        ["osv v1.2.3: failed, VENDORED.json: not read"]
    );
    assert!(look(Ok((vec![], vec![])), None).is_empty()); // a release with no dashboard/vendor/
}
