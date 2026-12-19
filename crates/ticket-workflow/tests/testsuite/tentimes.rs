// Scratch harness for the topic "ten times the data". Never committed.
// Run: TT_PRS=60 cargo test --release -p ticket-workflow --test testsuite tentimes -- --ignored --nocapture --test-threads=1
#![allow(dead_code, clippy::all, clippy::pedantic)]
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testkit::FakeJira;

use crate::common::ghworld::{answer, node, open_list, user, world_for};
use crate::common::jiraworld::{base, issue, SEARCH};
use crate::common::ticketworld::{self, T0};
use crate::common::World;

// ---- counting allocator (live bytes) ----
pub struct Counting;
pub static LIVE: AtomicI64 = AtomicI64::new(0);
pub static PEAK: AtomicI64 = AtomicI64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            let now =
                LIVE.fetch_add(layout.size() as i64, Ordering::Relaxed) + layout.size() as i64;
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        LIVE.fetch_sub(layout.size() as i64, Ordering::Relaxed);
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            let now =
                LIVE.fetch_add(layout.size() as i64, Ordering::Relaxed) + layout.size() as i64;
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        p
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new: usize) -> *mut u8 {
        let p = unsafe { System.realloc(ptr, layout, new) };
        if !p.is_null() {
            let now = LIVE.fetch_add(new as i64 - layout.size() as i64, Ordering::Relaxed)
                + new as i64
                - layout.size() as i64;
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        p
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

pub fn live_mb() -> f64 {
    LIVE.load(Ordering::Relaxed) as f64 / 1_048_576.0
}

// ---- clocks ----
#[repr(C)]
struct Ts {
    sec: i64,
    nsec: i64,
}
extern "C" {
    fn clock_gettime(clock: u32, ts: *mut Ts) -> i32;
}
pub fn thread_cpu() -> f64 {
    let mut ts = Ts { sec: 0, nsec: 0 };
    unsafe { clock_gettime(16, &mut ts) };
    ts.sec as f64 + ts.nsec as f64 / 1e9
}
pub fn process_cpu() -> f64 {
    let mut ts = Ts { sec: 0, nsec: 0 };
    unsafe { clock_gettime(12, &mut ts) };
    ts.sec as f64 + ts.nsec as f64 / 1e9
}
pub fn children_cpu() -> f64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_CHILDREN, &mut usage) };
    let t = |v: libc::timeval| v.tv_sec as f64 + v.tv_usec as f64 / 1e6;
    t(usage.ru_utime) + t(usage.ru_stime)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn out(n: usize, part: &str, what: &str, value: f64) {
    let line = format!("TT|{n}|{part}|{what}|{value:.4}");
    println!("{line}");
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("/tmp/tt-results-{n}.txt"))
    {
        let _ = writeln!(f, "{line}");
    }
}

fn sample_pid(n: usize, tag: &str, pid: u32, secs: u32) -> Option<std::process::Child> {
    let dir = std::env::var("TT_SAMPLE_DIR").ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    std::process::Command::new("sample")
        .arg(pid.to_string())
        .arg(secs.to_string())
        .arg("-file")
        .arg(format!("{dir}/{n}-{tag}.txt"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

fn sample_round_child(n: usize, tag: &str) -> Option<std::thread::JoinHandle<()>> {
    std::env::var("TT_SAMPLE_DIR").ok()?;
    let tag = tag.to_string();
    Some(std::thread::spawn(move || {
        for _ in 0..600 {
            let found = std::process::Command::new("pgrep")
                .args(["-f", "check --once --json"])
                .output();
            let pid = found.ok().and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .and_then(|l| l.trim().parse::<u32>().ok())
            });
            if let Some(pid) = pid {
                if let Some(mut child) = sample_pid(n, &tag, pid, 10) {
                    let _ = child.wait();
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }))
}

fn jira_diag(n: usize, label: &str, b: &Built, from: usize, report: &Value) {
    let seen = b.jira.seen();
    println!(
        "TTX|{n}|{label}|jira_calls_this_round|{}",
        seen.len() - from
    );
    for one in seen.iter().skip(from).take(30) {
        println!("TTX|{n}|{label}|jira|{} {}", one.method, one.path);
    }
    let text = report.to_string();
    println!(
        "TTX|{n}|{label}|report|{}",
        text.chars().take(1500).collect::<String>()
    );
}

// ---- the world ----
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next() as usize) % items.len()]
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const AUTHORS: [&str; 12] = [
    "ann", "bob", "cy", "dee", "eve", "fay", "gus", "hal", "ivy", "jon", "kim", "lee",
];
const PROJECTS: [&str; 6] = ["ALP", "BET", "GAM", "DEL", "EPS", "ZET"];
const WORDS: [&str; 24] = [
    "retry", "upload", "timeout", "header", "login", "cache", "queue", "limit", "batch", "token",
    "screen", "export", "import", "filter", "sort", "label", "price", "stock", "basket", "refund",
    "audit", "notice", "locale", "region",
];
const SENT: [&str; 6] = [
    "The service should keep the old value until the new one is confirmed by the other side.",
    "When the request fails twice in a row the user sees one message and no duplicate entries.",
    "Add a test for the empty list and for a list with more than one hundred entries.",
    "The change must not touch the stored data of customers that are already migrated.",
    "Log the reason once at info level and keep the details in the debug log only.",
    "Check the behaviour with the feature switch on and off before the release is cut.",
];

fn sentence(r: &mut Lcg, n: usize) -> String {
    (0..n).map(|_| *r.pick(&SENT)).collect::<Vec<_>>().join(" ")
}

fn title(r: &mut Lcg) -> String {
    format!(
        "{} the {} {}",
        ["Fix", "Add", "Rework", "Retry"][r.below(4) as usize],
        r.pick(&WORDS),
        r.pick(&WORDS)
    )
}

fn adf(r: &mut Lcg, blocks: usize) -> Value {
    let mut content = vec![json!({"type": "heading", "attrs": {"level": 2},
        "content": [{"type": "text", "text": "Description"}]})];
    for i in 0..blocks {
        match i % 3 {
            0 => content.push(json!({"type": "paragraph", "content": [
                {"type": "text", "text": sentence(r, 2)},
                {"type": "text", "text": " (see the spec)", "marks": [{"type": "strong"}]},
            ]})),
            1 => content.push(
                json!({"type": "bulletList", "content": (0..3).map(|_| json!({
                "type": "listItem", "content": [{"type": "paragraph", "content": [
                    {"type": "text", "text": sentence(r, 1)}]}]})).collect::<Vec<_>>()}),
            ),
            _ => content.push(json!({"type": "paragraph", "content": [
                {"type": "text", "text": sentence(r, 3)}]})),
        }
    }
    json!({"type": "doc", "version": 1, "content": content})
}

pub struct Built {
    pub w: World,
    pub jira: FakeJira,
    pub repos: usize,
    pub prs: usize,
    pub tickets: usize,
    pub first_mine: String,
}

fn status_of(i: usize) -> (&'static str, &'static str) {
    match i % 6 {
        0 => ("To Do", "new"),
        1 | 2 => ("In Progress", "indeterminate"),
        3 => ("Ready to Test", "indeterminate"),
        4 => ("Verified on Dev", "indeterminate"),
        _ => ("Pending", "indeterminate"),
    }
}

pub fn build(prs: usize) -> Built {
    let blocks: usize = std::env::var("TT_BLOCKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(9);
    let mut r = Lcg(7);
    let repos = (prs / 6).max(1);
    // tickets: N stories + 2N sub-tasks
    let stories = prs;
    let mut tickets: Vec<Value> = Vec::new();
    let mut story_keys: Vec<(String, String)> = Vec::new();
    for i in 0..stories {
        let key = format!("{}-{}", PROJECTS[i % 6], 1000 + i);
        let t = format!("{} {}", PROJECTS[i % 6].to_lowercase(), title(&mut r));
        let mut one = issue(&key, &t, "Story", status_of(i), Some("active"));
        one["fields"]["description"] = adf(&mut r, blocks);
        one["fields"]["updated"] = json!("2026-11-01T09:00:00.000+0000");
        one["fields"]["components"] = json!([{"name": "backend"}]);
        tickets.push(one);
        story_keys.push((key, t));
    }
    let mut sub_keys: Vec<String> = Vec::new();
    for i in 0..stories * 2 {
        let (parent, ptitle) = story_keys[i / 2].clone();
        let key = format!("{}-{}", PROJECTS[(i / 2) % 6], 5000 + i);
        let mut one = issue(
            &key,
            &format!("Part {}", title(&mut r)),
            "Sub-task",
            status_of(i + 1),
            Some("active"),
        );
        one["fields"]["parent"] = json!({"key": parent, "fields": {"summary": ptitle}});
        one["fields"]["description"] = adf(&mut r, blocks);
        one["fields"]["updated"] = json!("2026-11-01T09:00:00.000+0000");
        tickets.push(one);
        sub_keys.push(key);
    }
    // run 4: the fake Jira answers each search by its query (mine, parent in, key in), 100 a page, like Jira
    let mut routes = base(&tickets);
    routes.retain(|(route, _)| route != SEARCH);
    let list: Vec<(&str, &str)> = routes
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let jira = FakeJira::start_searching(
        &list,
        testkit::JiraSearch::of(SEARCH, tickets.clone(), "me-id", 100),
    );
    let repo_list: Vec<(String, String)> = (0..repos)
        .map(|i| (format!("acme/r{:03}", i + 1), format!("r{:03}", i + 1)))
        .collect();
    let refs: Vec<(&str, &str)> = repo_list
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let w = ticketworld::world_of(&jira, &refs);
    let per = prs / repos;
    let heads = remotes(&w, &repo_list, per);
    // github
    let mut answers = vec![user("me")];
    let mut first_mine = String::new();
    let mut mine_at = 0usize;
    for (ri, (full, name)) in repo_list.iter().enumerate() {
        let mut nodes: Vec<(u32, Value)> = Vec::new();
        let mut numbers = Vec::new();
        for pi in 0..per {
            let number = 100 + pi as u32;
            let head = heads[pi].clone();
            numbers.push(number);
            let mine = pi % 3 == 0;
            let author = if mine { "me" } else { *r.pick(&AUTHORS) };
            let (ttl, ticket) = if mine {
                let k = sub_keys[(mine_at * 7) % sub_keys.len()].clone();
                mine_at += 1;
                (format!("{k} {}", title(&mut r)), k)
            } else {
                let k = format!("{}-{}", r.pick(&PROJECTS), 9000 + r.below(500));
                (format!("{k} {}", title(&mut r)), k)
            };
            if mine && first_mine.is_empty() {
                first_mine = format!("{name}#{number}");
            }
            let _ = ticket;
            let n_threads = r.below(5) as usize;
            let threads: Vec<Value> = (0..n_threads)
                .map(|t| {
                    let by = *r.pick(&AUTHORS);
                    json!({"id": format!("PRRT_{ri}_{pi}_{t}"), "isResolved": r.below(3) == 0, "isOutdated": false,
                        "path": format!("src/{}/{}.rs", r.pick(&WORDS), r.pick(&WORDS)), "line": 10 + r.below(300),
                        "comments": {"nodes": [
                            {"id": format!("C{ri}{pi}{t}a"), "databaseId": 1000 + t, "author": {"login": by, "name": format!("Name of {by}")},
                             "body": sentence(&mut r, 1), "url": format!("https://github.test/{full}/pull/{number}#r{t}"), "createdAt": "2026-10-30T10:00:00Z"},
                            {"id": format!("C{ri}{pi}{t}b"), "databaseId": 2000 + t, "author": {"login": "me", "name": "Name of me"},
                             "body": sentence(&mut r, 1), "url": format!("https://github.test/{full}/pull/{number}#r{t}b"), "createdAt": "2026-10-30T11:00:00Z"}]},
                        "last": {"nodes": [
                            {"id": format!("C{ri}{pi}{t}b"), "databaseId": 2000 + t, "author": {"login": "me", "name": "Name of me"},
                             "body": sentence(&mut r, 1), "url": format!("https://github.test/{full}/pull/{number}#r{t}b"), "createdAt": "2026-10-30T11:00:00Z"}]}})
                })
                .collect();
            let n_reviews = r.below(4) as usize;
            let reviews: Vec<Value> = (0..n_reviews)
                .map(|k| {
                    let by = *r.pick(&AUTHORS);
                    let rstate = ["APPROVED", "COMMENTED", "CHANGES_REQUESTED"][r.below(3) as usize];
                    json!({"id": format!("R{ri}{pi}{k}"), "url": format!("https://github.test/{full}/pull/{number}#pullrequestreview-{k}"),
                        "state": rstate,
                        "body": sentence(&mut r, 1), "submittedAt": "2026-10-31T09:00:00Z", "createdAt": "2026-10-31T09:00:00Z",
                        "author": {"login": by, "name": format!("Name of {by}")}, "commit": {"oid": head.clone()}})
                })
                .collect();
            let n_comments = r.below(3) as usize;
            let comments: Vec<Value> = (0..n_comments)
                .map(|k| {
                    let by = *r.pick(&AUTHORS);
                    json!({"id": format!("IC{ri}{pi}{k}"), "url": format!("https://github.test/{full}/pull/{number}#issuecomment-{k}"),
                        "createdAt": "2026-10-31T12:00:00Z", "body": sentence(&mut r, 1), "isMinimized": false,
                        "author": {"login": by, "name": format!("Name of {by}")}})
                })
                .collect();
            let contexts: Vec<Value> = (0..8)
                .map(|k| { let conclusion = if k == 7 && pi % 4 == 0 { "FAILURE" } else { "SUCCESS" }; json!({"__typename": "CheckRun", "name": format!("job-{k}"), "detailsUrl": format!("https://ci.test/{ri}/{pi}/{k}"),
                    "startedAt": "2026-11-01T08:00:00Z", "completedAt": "2026-11-01T08:05:00Z", "status": "COMPLETED",
                    "conclusion": conclusion, "isRequired": k < 3})})
                .collect();
            let requests: Vec<Value> = if mine || r.below(2) == 0 {
                vec![]
            } else {
                vec![json!({"requestedReviewer": {"login": "me", "name": "Name of me"}})]
            };
            let extra = json!({
                "headRefOid": head.clone(),
                "body": sentence(&mut r, 3), "createdAt": "2026-10-29T09:00:00Z", "updatedAt": "2026-11-01T09:00:00Z",
                "additions": 10 + r.below(300), "deletions": r.below(80),
                "reviewThreads": {"nodes": threads}, "reviews": {"nodes": reviews}, "comments": {"nodes": comments},
                "reviewRequests": {"nodes": requests},
                "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS", "contexts": {"nodes": contexts}}}}]},
            });
            nodes.push((number, node(number, author, &ttl, &extra)));
        }
        answers.push(open_list(full, &numbers));
        answers.push(answer(
            &["api", "graphql"],
            &[&format!("name={name}")],
            &world_for(&nodes).to_string(),
        ));
    }
    answers.push(answer(
        &["api", "graphql"],
        &["refPrefix"],
        &json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
    ));
    answers.push(crate::common::ghworld::merged_by_me(&json!([])));
    w.s.world(&json!({ "answers": answers }).to_string());
    Built {
        w,
        jira,
        repos,
        prs,
        tickets: tickets.len(),
        first_mine,
    }
}

// ---- run 4: one local bare remote per repo, so clones work and the trial merge runs for real ----
fn git_in(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=measure",
            "-c",
            "user.email=measure@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", "2026-10-29T09:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-10-29T09:00:00Z")
        .output()
        .unwrap_or_else(|why| panic!("git runs: {why}"));
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// One template remote: main, one branch feature/x-N per PR (its own file), then main one commit ahead.
/// Copied once per repo; the sandbox's git reads https://github.com/<repo>.git from the copy. Returns the PR heads.
fn remotes(w: &World, repos: &[(String, String)], per: usize) -> Vec<String> {
    let t = Instant::now();
    let root = w.s.root().join("remotes");
    std::fs::create_dir_all(&root).unwrap();
    let template = testkit::git_remote(&root);
    let seed = root.join("seed");
    std::fs::create_dir_all(&seed).unwrap();
    git_in(&seed, &["init", "-q", "-b", "main"]);
    git_in(
        &seed,
        &["remote", "add", "origin", template.to_str().unwrap()],
    );
    let body: String = (0..200)
        .map(|i| format!("line {i} of the service code\n"))
        .collect();
    std::fs::write(seed.join("base.txt"), &body).unwrap();
    git_in(&seed, &["add", "."]);
    git_in(&seed, &["commit", "-q", "-m", "first"]);
    let mut heads = Vec::new();
    for pi in 0..per {
        let branch = format!("feature/x-{}", 100 + pi);
        git_in(&seed, &["checkout", "-q", "-b", &branch, "main"]);
        std::fs::write(
            seed.join(format!("part{pi}.txt")),
            format!("the change of PR {pi}\n"),
        )
        .unwrap();
        git_in(&seed, &["add", "."]);
        git_in(&seed, &["commit", "-q", "-m", &format!("change {pi}")]);
        heads.push(git_in(&seed, &["rev-parse", "HEAD"]));
    }
    git_in(&seed, &["checkout", "-q", "main"]);
    std::fs::write(seed.join("main.txt"), "main moved on\n").unwrap();
    git_in(&seed, &["add", "."]);
    git_in(&seed, &["commit", "-q", "-m", "main moves"]);
    git_in(&seed, &["push", "-q", "origin", "--all"]);
    for (full, _) in repos {
        let to = root.join(format!("{full}.git"));
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        let ok = std::process::Command::new("cp")
            .arg("-R")
            .arg(&template)
            .arg(&to)
            .status()
            .unwrap();
        assert!(ok.success(), "copy of the template remote");
    }
    let url = root.to_string_lossy().replace('\\', "/");
    std::fs::write(
        w.s.home().join(".gitconfig"),
        format!(
            "[user]\n\tname = Me\n\temail = me@example.test\n[init]\n\tdefaultBranch = main\n\
             [url \"{url}/\"]\n\tinsteadOf = https://github.com/\n"
        ),
    )
    .unwrap();
    println!(
        "TTX|remotes|{} repos, {per} branches each, {:.1} s",
        repos.len(),
        t.elapsed().as_secs_f64()
    );
    heads
}

// ---- spans ----
pub fn spans(w: &World) -> Vec<serde_json::Map<String, Value>> {
    let text =
        std::fs::read_to_string(w.s.state().join("logs").join("spans.log")).unwrap_or_default();
    prw_core::spans::Spans::parsed(&text)
}

/// sums by (span, step, part) after `skip` lines
pub fn sums(lines: &[serde_json::Map<String, Value>]) -> BTreeMap<String, (usize, f64, f64, f64)> {
    let mut m: BTreeMap<String, (usize, f64, f64, f64)> = BTreeMap::new();
    for l in lines {
        let name = l.get("span").and_then(Value::as_str).unwrap_or("?");
        if !(name.starts_with("check.") || name.ends_with(".call") || name == "jira.call") {
            continue;
        }
        let mut key = name.to_string();
        if let Some(s) = l.get("step").and_then(Value::as_str) {
            key += &format!(" {s}");
        }
        if let Some(s) = l.get("part").and_then(Value::as_str) {
            key += &format!("/{s}");
        }
        let e = m.entry(key).or_default();
        e.0 += 1;
        e.1 += l.get("ms").and_then(Value::as_f64).unwrap_or(0.0);
        e.2 += l.get("cpu_ms").and_then(Value::as_f64).unwrap_or(0.0);
        e.3 =
            e.3.max(l.get("mem_mb").and_then(Value::as_f64).unwrap_or(0.0));
    }
    m
}

fn check_cli(w: &World, now: &str) -> (f64, f64, Value) {
    let c0 = children_cpu();
    let t0 = Instant::now();
    let v = ticketworld::check(w, now);
    (children_cpu() - c0, t0.elapsed().as_secs_f64(), v)
}

// ---- the split of the children's CPU: a `git` that is split-git first on the PATH (run 6) ----
static SPLIT_LOG: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static SPLIT_SECURITY: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// From here on every `git` the test process and its children start is split-git (the real git is found first).
fn split_setup(n: usize, w: &World) {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let Some(real) = std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|p| p.is_file())
    else {
        return;
    };
    let folder = w.s.root().join("split-bin");
    let _ = std::fs::create_dir_all(&folder);
    let _ = std::os::unix::fs::symlink(w.s.fake("split-git"), folder.join("git"));
    let log = std::path::PathBuf::from(format!("/tmp/tt-split-{n}.log"));
    let _ = std::fs::remove_file(&log);
    std::env::set_var("TT_SPLIT_REAL_GIT", &real);
    std::env::set_var("TT_SPLIT_LOG", &log);
    let mut dirs = vec![folder];
    dirs.extend(std::env::split_paths(&path));
    std::env::set_var("PATH", std::env::join_paths(dirs).unwrap());
    let _ = SPLIT_LOG.set(log);
    let _ = SPLIT_SECURITY.set(w.s.root().join("security-calls.log"));
    println!("TTX|split|real git {}", real.display());
}

fn file_len(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// (split log bytes, security log bytes) now
fn split_mark() -> (u64, u64) {
    (
        SPLIT_LOG.get().map(|p| file_len(p)).unwrap_or(0),
        SPLIT_SECURITY.get().map(|p| file_len(p)).unwrap_or(0),
    )
}

/// Prints the split of the work since `mark`: per git subcommand calls, git CPU, wall, wrapper CPU; the sum; the other
/// children's CPU = `children` - git - wrapper; the fake keychain program's calls.
fn split_report(n: usize, phase: &str, mark: (u64, u64), end: (u64, u64), children: f64) {
    let Some(log) = SPLIT_LOG.get() else { return };
    let text = std::fs::read(log).unwrap_or_default();
    let text = String::from_utf8_lossy(
        &text[(mark.0 as usize).min(text.len())..(end.0 as usize).min(text.len())],
    )
    .into_owned();
    // (calls, git cpu, wall, wrapper cpu)
    let mut by: BTreeMap<String, (f64, f64, f64, f64)> = BTreeMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 6 {
            continue;
        }
        let v: Vec<f64> = f[1..].iter().map(|x| x.parse().unwrap_or(0.0)).collect();
        let e = by.entry(f[0].to_string()).or_default();
        e.0 += 1.0;
        e.1 += v[0] + v[1];
        e.2 += v[2];
        e.3 += v[3] + v[4];
    }
    let (mut calls, mut cpu, mut wall, mut wrap) = (0.0, 0.0, 0.0, 0.0);
    for (sub, (c, g, wl, wr)) in &by {
        let part = format!("split {phase} git {sub}");
        out(n, &part, "calls", *c);
        out(n, &part, "git_cpu_s", *g);
        out(n, &part, "wall_s", *wl);
        out(n, &part, "wrapper_cpu_s", *wr);
        calls += c;
        cpu += g;
        wall += wl;
        wrap += wr;
    }
    let part = format!("split {phase} git_total");
    out(n, &part, "calls", calls);
    out(n, &part, "git_cpu_s", cpu);
    out(n, &part, "wall_s", wall);
    out(n, &part, "wrapper_cpu_s", wrap);
    let part = format!("split {phase} children");
    out(n, &part, "children_cpu_s", children);
    out(n, &part, "other_cpu_s", children - cpu - wrap);
    let security = SPLIT_SECURITY
        .get()
        .and_then(|p| std::fs::read(p).ok())
        .map(|t| {
            t[(mark.1 as usize).min(t.len())..(end.1 as usize).min(t.len())]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
        })
        .unwrap_or(0);
    out(n, &part, "keychain_program_calls", security as f64);
}

fn knob(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn prs_n() -> usize {
    std::env::var("TT_PRS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60)
}

#[test]
#[ignore]
fn tentimes_world_and_rounds() {
    let n = prs_n();
    let _ = std::fs::remove_file(format!("/tmp/tt-results-{n}.txt"));
    let t0 = Instant::now();
    let b = build(n);
    out(n, "world", "build_wall_s", t0.elapsed().as_secs_f64());
    out(n, "world", "repos", b.repos as f64);
    out(n, "world", "tickets", b.tickets as f64);
    out(
        n,
        "world",
        "gh_world_bytes",
        std::fs::metadata(b.w.s.root().join("gh-world.json"))
            .map(|m| m.len())
            .unwrap_or(0) as f64,
    );
    split_setup(n, &b.w);
    // cold round
    let jira0 = b.jira.seen().len();
    let mark0 = split_mark();
    let (cpu, wall, cold_report) = check_cli(&b.w, T0);
    split_report(n, "round1_cold", mark0, split_mark(), cpu);
    jira_diag(n, "round1_cold", &b, jira0, &cold_report);
    out(n, "round1_cold", "cpu_s", cpu);
    out(n, "round1_cold", "wall_s", wall);
    let all = spans(&b.w);
    let cold = sums(&all);
    for (k, (c, ms, cpu, mem)) in &cold {
        out(n, &format!("round1_cold {k}"), "count", *c as f64);
        out(n, &format!("round1_cold {k}"), "ms", *ms);
        out(n, &format!("round1_cold {k}"), "cpu_ms", *cpu);
        out(n, &format!("round1_cold {k}"), "mem_mb", *mem);
    }
    let seen_after_cold = all.len();
    // steady rounds
    let mut cpus = Vec::new();
    let mut walls = Vec::new();
    let mut per_round: Vec<BTreeMap<String, (usize, f64, f64, f64)>> = Vec::new();
    let steady = knob("TT_STEADY", 3);
    let mut marks = Vec::new();
    for i in 0..steady {
        let before = spans(&b.w).len();
        let jira_before = b.jira.seen().len();
        let m0 = split_mark();
        let (cpu, wall, report) = check_cli(&b.w, &format!("2026-11-02T09:{:02}:00Z", 5 + i * 5));
        marks.push((m0, split_mark()));
        jira_diag(n, &format!("round_steady_{i}"), &b, jira_before, &report);
        cpus.push(cpu);
        walls.push(wall);
        per_round.push(sums(&spans(&b.w)[before..]));
    }
    let mid = {
        let mut ix: Vec<usize> = (0..steady).collect();
        ix.sort_by(|a, b| cpus[*a].partial_cmp(&cpus[*b]).unwrap());
        ix[steady / 2]
    };
    split_report(n, "round_steady", marks[mid].0, marks[mid].1, cpus[mid]);
    out(n, "round_steady", "cpu_s", cpus[mid]);
    out(n, "round_steady", "wall_s", walls[mid]);
    for (k, (c, ms, cpu, mem)) in &per_round[mid] {
        out(n, &format!("round_steady {k}"), "count", *c as f64);
        out(n, &format!("round_steady {k}"), "ms", *ms);
        out(n, &format!("round_steady {k}"), "cpu_ms", *cpu);
        out(n, &format!("round_steady {k}"), "mem_mb", *mem);
    }
    let _ = seen_after_cold;
    if let Some(handle) = sample_round_child(n, "round") {
        let _ = check_cli(&b.w, "2026-11-02T09:58:00Z");
        let _ = handle.join();
    }
    for l in crate::common::loopworld::log(&b.w.s, "actions")
        .iter()
        .filter(|l| l.contains("tt-by-ticket"))
        .take(1)
    {
        out(
            n,
            "round1_cold",
            "by_ticket_scans_total_in_round",
            l.rsplit(' ').next().unwrap().parse::<f64>().unwrap_or(0.0),
        );
    }
    if knob("TT_NOTRIAGE", 1) == 1 {
        std::env::set_var("TT_NO_TRIAGE", "1");
        let mut c = Vec::new();
        for i in 0..knob("TT_STEADY", 3) {
            let (cpu, _wall, _) = check_cli(&b.w, &format!("2026-11-02T09:{:02}:00Z", 40 + i * 5));
            c.push(cpu);
        }
        out(n, "round_without_triage", "cpu_s", median(c));
        std::env::remove_var("TT_NO_TRIAGE");
    }
    // sizes of the rows kept
    let db = prw_store::store::open(&b.w.s.state().join("pr-watch.db")).unwrap();
    let rows: Vec<(String, i64)> = db
        .rx()
        .query_map(
            "SELECT name, length(value) FROM serve ORDER BY length(value) DESC LIMIT 8",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .unwrap();
    for (name, len) in rows {
        out(n, &format!("serve_row {name}"), "bytes", len as f64);
    }
    out(
        n,
        "db",
        "file_bytes",
        std::fs::metadata(b.w.s.state().join("pr-watch.db"))
            .map(|m| m.len())
            .unwrap_or(0) as f64,
    );
    let gh_calls = b.w.s.github_seen().len();
    out(n, "calls", "github_total_after_4_rounds", gh_calls as f64);
    out(
        n,
        "calls",
        "jira_total_after_4_rounds",
        b.jira.seen().len() as f64,
    );
    if knob("TT_ONLYROUNDS", 0) == 0 {
        inprocess(n, &b);
    }
    std::mem::forget(b);
}

fn checks_done(w: &World) -> usize {
    crate::common::loopworld::log(&w.s, "actions")
        .iter()
        .filter(|l| l.contains(" check: "))
        .count()
}

fn inprocess(n: usize, b: &Built) {
    use prw_backend::slices::{Sent, TT_PIECES, TT_READS, TT_READ_CPU_US};
    let skip_round = knob("TT_SKIPROUND", 0) == 1;
    use prw_backend::Backend;
    // config: no check of its own while we measure
    let cfg = std::fs::read_to_string(b.w.s.state().join("config.json")).unwrap();
    let mut cfg: Value = serde_json::from_str(&cfg).unwrap();
    cfg["check_interval"] = json!(3600);
    cfg["after_hours_interval"] = json!(3600);
    std::fs::write(b.w.s.state().join("config.json"), cfg.to_string()).unwrap();
    let notified = b.w.s.home().join("notified.log");
    let env = [
        ("PRW_NOW", "2026-11-02T10:00:00Z"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
    ];
    let live0 = live_mb();
    let server = crate::common::server::Server::start(&b.w.s, &env);
    std::thread::sleep(Duration::from_secs(5));
    let rt = server.runtime.clone();
    out(n, "mem", "live_mb_after_server_start", live_mb());
    out(n, "mem", "live_mb_before_server_start", live0);
    // settle: wait until no check is running (the start may have started one)
    let mut last = checks_done(&b.w);
    for _ in 0..60 {
        std::thread::sleep(Duration::from_secs(2));
        let now = checks_done(&b.w);
        if now == last {
            break;
        }
        last = now;
    }
    // settle: no read of the app's own under way
    {
        let mut seen = TT_READS.load(Ordering::Relaxed);
        let mut quiet = 0;
        while quiet < 4 {
            std::thread::sleep(Duration::from_secs(5));
            let now = TT_READS.load(Ordering::Relaxed);
            if now == seen {
                quiet += 1
            } else {
                quiet = 0;
                seen = now
            }
        }
        std::thread::sleep(Duration::from_secs(knob("TT_SETTLE", 5) as u64));
    }
    let live_pre = live_mb();
    out(n, "mem", "live_mb_settled_after_server_start", live_mb());
    // ---- the unit: one scan of all PR pictures, and how many scans a page read makes ----
    {
        let db = prw_store::store::open(&b.w.s.state().join("pr-watch.db")).unwrap();
        let mut costs = Vec::new();
        for _ in 0..3 {
            let t = thread_cpu();
            let n_keys = prw_tickets::tt_by_ticket_once(&db);
            costs.push(thread_cpu() - t);
            out(n, "unit", "tickets_with_own_prs", n_keys as f64);
        }
        out(n, "unit", "one_by_ticket_scan_cpu_s", median(costs));
        let c0 = prw_tickets::tt_by_ticket_calls();
        let _ = Sent::read(&rt);
        out(
            n,
            "unit",
            "by_ticket_scans_in_one_read_all",
            (prw_tickets::tt_by_ticket_calls() - c0) as f64,
        );
        let c0 = prw_tickets::tt_by_ticket_calls();
        let _ = Backend::get(&rt, "/api/tickets");
        out(
            n,
            "unit",
            "by_ticket_scans_in_one_tickets_route",
            (prw_tickets::tt_by_ticket_calls() - c0) as f64,
        );
    }
    // ---- (d) memory held by one reading, and the transient peak of a read ----
    {
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let held = Sent::read(&rt);
        let after = LIVE.load(Ordering::Relaxed);
        out(
            n,
            "mem",
            "one_reading_held_mb",
            (after - base) as f64 / 1_048_576.0,
        );
        out(
            n,
            "mem",
            "one_read_transient_peak_mb",
            (PEAK.load(Ordering::Relaxed) - base) as f64 / 1_048_576.0,
        );
        drop(held);
        let t = Instant::now();
        let (code, v) = Backend::get(&rt, "/api/tickets");
        let _ = (code, t);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let (_c, v2) = Backend::get(&rt, "/api/tickets");
        let after = LIVE.load(Ordering::Relaxed);
        out(
            n,
            "mem",
            "tickets_answer_held_mb",
            (after - base) as f64 / 1_048_576.0,
        );
        out(
            n,
            "mem",
            "tickets_read_transient_peak_mb",
            (PEAK.load(Ordering::Relaxed) - base) as f64 / 1_048_576.0,
        );
        drop((v, v2));
    }
    // ---- (a) page reads ----
    let mut runs: Vec<(f64, Vec<(&'static str, f64)>)> = Vec::new();
    let mut sizes: BTreeMap<&'static str, usize> = BTreeMap::new();
    for i in 0..knob("TT_READN", 5) {
        TT_PIECES.with(|p| p.borrow_mut().clear());
        let t = thread_cpu();
        let found = Sent::read(&rt);
        let spent = thread_cpu() - t;
        let pieces = TT_PIECES.with(|p| p.borrow().clone());
        if i == 0 {
            for (k, v) in &found {
                sizes.insert(k, v.to_string().len());
            }
        }
        runs.push((spent, pieces));
    }
    let label = |i: usize| match i {
        0 => "first",
        1 => "second",
        _ => "later",
    };
    out(n, "read_all(8 slices)", "first_cpu_s", runs[0].0);
    if runs.len() > 1 {
        out(n, "read_all(8 slices)", "second_cpu_s", runs[1].0);
    }
    if runs.len() > 2 {
        out(
            n,
            "read_all(8 slices)",
            "later_median_cpu_s",
            median(runs[2..].iter().map(|r| r.0).collect()),
        );
    }
    let names: Vec<&'static str> = runs[0].1.iter().map(|p| p.0).collect();
    for (ix, name) in names.iter().enumerate() {
        let get = |r: &(f64, Vec<(&'static str, f64)>)| r.1.get(ix).map_or(0.0, |p| p.1) / 1000.0;
        out(
            n,
            &format!("read_piece {name}"),
            "first_cpu_s",
            get(&runs[0]),
        );
        if runs.len() > 1 {
            out(
                n,
                &format!("read_piece {name}"),
                "second_cpu_s",
                get(&runs[1]),
            );
        }
        if runs.len() > 2 {
            out(
                n,
                &format!("read_piece {name}"),
                "later_median_cpu_s",
                median(runs[2..].iter().map(get).collect()),
            );
        }
    }
    let _ = label;
    for (k, len) in &sizes {
        out(n, &format!("slice_json {k}"), "bytes", *len as f64);
    }
    // the window's own parse of each slice (to_string + parse)
    let sl = rt.slices.load();
    let parse_cost = |name: &str, f: &dyn Fn(&str) -> bool, v: &Value| {
        let mut costs = Vec::new();
        for _ in 0..3 {
            let t = thread_cpu();
            let text = v.to_string();
            let ok = f(&text);
            costs.push(thread_cpu() - t);
            assert!(ok, "{name} parses");
        }
        out(n, &format!("window_parse {name}"), "cpu_s", median(costs));
    };
    parse_cost(
        "my_prs",
        &|t| prw_window::myprs::MyPrs::parse(t).is_ok(),
        &sl.my_prs,
    );
    parse_cost(
        "reviews",
        &|t| prw_window::reviews::Reviews::parse(t).is_ok(),
        &sl.reviews,
    );
    parse_cost(
        "queue",
        &|t| prw_window::queue::QueueAnswer::parse(t).is_ok(),
        &sl.queue,
    );
    parse_cost(
        "panel",
        &|t| prw_window::panel::PanelAnswer::parse(t).is_ok(),
        &sl.panel,
    );
    drop(sl);
    // other page reads through the routes
    for path in [
        "/api/tickets",
        "/api/sessions?page=0",
        "/api/errors",
        "/api/summary",
    ] {
        let mut costs = Vec::new();
        let mut len = 0;
        for _ in 0..knob("TT_ROUTEN", 4) {
            let t = thread_cpu();
            let (code, v) = Backend::get(&rt, path);
            costs.push(thread_cpu() - t);
            len = v.to_string().len();
            assert!(code == 200 || path.contains("sessions"), "{path} {code}");
        }
        out(n, &format!("route {path}"), "first_cpu_s", costs[0]);
        if costs.len() > 1 {
            out(n, &format!("route {path}"), "second_cpu_s", costs[1]);
        }
        if costs.len() > 2 {
            out(
                n,
                &format!("route {path}"),
                "later_median_cpu_s",
                median(costs[2..].to_vec()),
            );
        }
        out(n, &format!("route {path}"), "json_bytes", len as f64);
    }
    if let Some(mut child) = sample_pid(n, "reads", std::process::id(), 10) {
        let began = Instant::now();
        let mut loops = 0.0;
        while began.elapsed() < Duration::from_secs(11) {
            let _ = Sent::read(&rt);
            let _ = Backend::get(&rt, "/api/tickets");
            loops += 1.0;
        }
        let _ = child.wait();
        out(
            n,
            "sample_reads",
            "loops_of_read_and_tickets_route_in_11s",
            loops,
        );
    }
    // ---- (d) memory ----
    out(n, "mem", "live_mb_after_reads", live_mb());
    out(
        n,
        "mem",
        "slices_held_mb_est",
        sizes.values().sum::<usize>() as f64 / 1_048_576.0,
    );
    out(
        n,
        "mem",
        "peak_live_mb",
        PEAK.load(Ordering::Relaxed) as f64 / 1_048_576.0,
    );
    let _ = live_pre;
    // ---- (b') a round inside the app: reads during the round ----
    if !skip_round {
        let reads0 = TT_READS.load(Ordering::Relaxed);
        let cpu0 = TT_READ_CPU_US.load(Ordering::Relaxed);
        let (p0, c0, t0) = (process_cpu(), children_cpu(), Instant::now());
        let done0 = checks_done(&b.w);
        let split0 = split_mark();
        let _ = server.api("POST", "/api/action", &json!({"action": "run"}));
        let mut ok = false;
        for _ in 0..600 {
            if checks_done(&b.w) > done0 {
                ok = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        std::thread::sleep(Duration::from_secs(3));
        out(n, "app_round", "finished", if ok { 1.0 } else { 0.0 });
        out(n, "app_round", "wall_s", t0.elapsed().as_secs_f64());
        out(
            n,
            "app_round",
            "process_cpu_s_incl_fakes",
            process_cpu() - p0,
        );
        out(n, "app_round", "children_cpu_s", children_cpu() - c0);
        split_report(n, "app_round", split0, split_mark(), children_cpu() - c0);
        out(
            n,
            "app_round",
            "reads",
            (TT_READS.load(Ordering::Relaxed) - reads0) as f64,
        );
        out(
            n,
            "app_round",
            "reads_cpu_s",
            (TT_READ_CPU_US.load(Ordering::Relaxed) - cpu0) as f64 / 1e6,
        );
    }
    // ---- (c) frames ----
    frames(n, &rt, &b.first_mine);
    out(n, "mem", "live_mb_after_frames", live_mb());
    server.stop();
}

fn frames(n: usize, rt: &std::sync::Arc<prw_backend::AppRuntime>, first_mine: &str) {
    use eframe::egui::{self, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use prw_window::app::App;
    use prw_window::pane::Pane;
    use prw_window::window::Window;
    let screens: [(&str, Option<Pane>); 4] = [
        ("My PRs", None),
        ("My tickets", Some(Pane::Tickets)),
        ("PR reviews", Some(Pane::Reviews)),
        ("Sessions", Some(Pane::Sessions)),
    ];
    for (name, pane) in screens {
        let dir = std::env::temp_dir().join(format!("tt-layout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("{}.json", name.replace(' ', "-")));
        let _ = std::fs::remove_file(&file);
        // run 4: `sample` of this process over the first frames and the wait for rows (240 and up)
        let mut sampler = if n >= 240 {
            sample_pid(
                n,
                &format!("frames-{}", name.replace(' ', "-")),
                std::process::id(),
                12,
            )
        } else {
            None
        };
        if sampler.is_some() {
            std::thread::sleep(Duration::from_millis(1500));
        }
        let prw = prw_app::backend::BackendPrw::new(rt.clone(), prw_window::wake::Wake::default());
        let first = first_mine.to_string();
        let mut harness: Harness<'static, App> = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .with_context_setup(Window::setup)
            .build_eframe(move |_cc| {
                let mut app = App::new(file, Box::new(prw));
                match pane {
                    Some(p) => {
                        app.close_pane(Pane::List);
                        app.close_pane(Pane::Detail);
                        app.focus_pane(p);
                    }
                    None => app.state.selected = Some(first),
                }
                app
            });
        // data arrives through channels: let it
        let t = Instant::now();
        let mut first_frames = Vec::new();
        for _ in 0..12 {
            let c = thread_cpu();
            harness.step();
            first_frames.push(thread_cpu() - c);
            std::thread::sleep(Duration::from_millis(30));
        }
        out(
            n,
            &format!("frame {name}"),
            "first_12_frames_max_cpu_s",
            first_frames.iter().cloned().fold(0.0, f64::max),
        );
        out(
            n,
            &format!("frame {name}"),
            "first_12_frames_sum_cpu_s",
            first_frames.iter().sum(),
        );
        let began = Instant::now();
        loop {
            harness.run_steps(3);
            if prw_window::longlist::LongList::tally(&harness.ctx).rows > 0
                || began.elapsed() > Duration::from_secs(knob("TT_FRAMEWAIT", 90) as u64)
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        out(
            n,
            &format!("frame {name}"),
            "wait_for_rows_s",
            began.elapsed().as_secs_f64(),
        );
        harness.run_steps(10);
        let _ = t;
        let measure = |harness: &mut Harness<'static, App>| -> (f64, f64) {
            let mut times = Vec::new();
            for _ in 0..9 {
                let c = thread_cpu();
                harness.step();
                times.push(thread_cpu() - c);
            }
            let max = times.iter().cloned().fold(0.0, f64::max);
            (median(times), max)
        };
        let tally = prw_window::longlist::LongList::tally(&harness.ctx);
        out(n, &format!("frame {name}"), "list_rows", tally.rows as f64);
        out(
            n,
            &format!("frame {name}"),
            "list_drawn",
            tally.drawn as f64,
        );
        let (top, topmax) = measure(&mut harness);
        out(n, &format!("frame {name} top"), "median_cpu_s", top);
        out(n, &format!("frame {name} top"), "max_cpu_s", topmax);
        // scrolled to the middle: wheel over the list until about half its height has passed
        let area = harness.ctx.content_rect();
        let at = egui::pos2(area.center().x * 0.45, area.center().y);
        let rows = tally.rows.max(1) as f32;
        let total = rows * 60.0;
        let mut moved = 0.0;
        while moved < total / 2.0 {
            harness.hover_at(at);
            harness.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                modifiers: Modifiers::NONE,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
            });
            harness.step();
            moved += 400.0;
        }
        harness.run_steps(3);
        let tally2 = prw_window::longlist::LongList::tally(&harness.ctx);
        out(n, &format!("frame {name}"), "scrolled_px", moved as f64);
        out(
            n,
            &format!("frame {name}"),
            "list_drawn_scrolled",
            tally2.drawn as f64,
        );
        let (mid, midmax) = measure(&mut harness);
        out(n, &format!("frame {name} middle"), "median_cpu_s", mid);
        out(n, &format!("frame {name} middle"), "max_cpu_s", midmax);
        // a search word typed
        harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
        harness.run_steps(3);
        let typed_at = thread_cpu();
        harness
            .get_by_role(egui::accesskit::Role::TextInput)
            .type_text("retry");
        let typed = thread_cpu() - typed_at;
        out(
            n,
            &format!("frame {name} search"),
            "typing_5_letters_total_cpu_s",
            typed,
        );
        harness.run_steps(3);
        let (srch, srchmax) = measure(&mut harness);
        out(n, &format!("frame {name} search"), "median_cpu_s", srch);
        out(n, &format!("frame {name} search"), "max_cpu_s", srchmax);
        if let Some(child) = sampler.as_mut() {
            let _ = child.wait();
        }
    }
}
