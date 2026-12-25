use jiff::ToSpan as _;
use prw_dev::errors::world::Real as ErrorsWorld;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::masters::Masters;
use prw_dev::session::sources::SessionSources as _;
use prw_dev::session::world::Real as SessionWorld;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GEMINI_API: Step = Step::Agy(Pool::Gemini, Way::Api);

const CLAUDE: &str = r#"#!/bin/sh
case "$2" in "You are pr-watch's messenger"*) printf '%s\n' "$2" >> "$OUT/tell"; echo SENT; exit 0 ;; esac
printf '%s\n' "$@" > "$OUT/args"
pwd > "$OUT/cwd"
for look in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
  cat "$TOOLS_DIR"/sessions/*.pid > "$OUT/pid" 2>/dev/null && [ -s "$OUT/pid" ] && break
  sleep 0.1
done
echo $$ > "$OUT/own"
echo "who=$WHO fold=$QUEUE_NO_FOLD incremental=$CARGO_INCREMENTAL tools=${PR_WATCH_TOOLS-none} held=${HELD-none} key=${ANTHROPIC_API_KEY-none} runner=${PRW_RUNNER-none} ttl=${CLAUDE_CODE_PROMPT_CACHE_TTL-none}" > "$OUT/env"
echo "pager=${PAGER-none} git=${GIT_PAGER-none} nextest=${NEXTEST_PAGER-none}" > "$OUT/pager"
echo "${ANTHROPIC_AUTH_TOKEN-none}" > "$OUT/token"
echo "${GEMINI_API_KEY-none}" > "$OUT/gemini"
echo '{"type":"system","subtype":"init","session_id":"s1","model":"claude-opus-5-5"}'
echo '{"type":"result","result":"READY - build","session_id":"s1"}'
echo "a warning" >&2
"#;

const OWN: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$OUT/own-words"
exec "$PRW_DEV" "$@"
"#;

const SECURITY: &str = r#"#!/bin/sh
echo "$*" >> "$OUT/security"
case "$*" in
  *prw-gemini-api-key*) [ -n "$GEMINI_KEYCHAIN" ] || exit 44; echo "$GEMINI_KEYCHAIN" ;;
  *) [ -n "$KEYCHAIN" ] || exit 44; echo "$KEYCHAIN" ;;
esac
"#;

const ANT: &str = r#"#!/bin/sh
[ "$*" = "auth print-credentials --access-token" ] && [ -n "$ANT_TOKEN" ] || exit 1
echo "$ANT_TOKEN"
"#;

const AGY: &str = r#"#!/bin/sh
[ "$2" = "/usage" ] && { echo "$*" >> "$OUT/agy-usage"; exit 3; }
for word; do [ "$last" = "--model" ] && model=$word; [ "$last" = "--settings" ] && settings=$word; [ "$last" = "--add-dir" ] && guard_dir=$word; last=$word; done
echo "$model $last key=${GEMINI_API_KEY-none} api=${ANTHROPIC_API_KEY-none} settings=${settings-none}" >> "$OUT/agy"
printf '%s\n' "$@" >> "$OUT/agy-args"
printf '%s\n' "$2" > "$OUT/agy-prompt"
[ -f "$guard_dir/task.txt" ] && cp "$guard_dir/task.txt" "$OUT/agy-task"
[ -n "$LEAK" ] && echo "agy: the key $GEMINI_API_KEY was refused" >&2
[ -n "$REFUSAL" ] && { cat "$REFUSAL" >&2; exit 3; }
echo 'AGY_ERROR: {"short_error":"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 2h49m28s."}' >&2
exit 3
"#;

struct Home {
    top: PathBuf,
    tools: PathBuf,
    repo: PathBuf,
    out: PathBuf,
}

fn program(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn home(name: &str) -> Home {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sessionreal-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    fs::create_dir_all(&top).unwrap();
    let top = fs::canonicalize(top).unwrap();
    let h = Home {
        tools: top.join("tools"),
        repo: top.join("repo"),
        out: top.join("out"),
        top,
    };
    for dir in [
        h.tools.join("runner"),
        h.tools.join("state"),
        h.repo.clone(),
        h.out.clone(),
        h.top.join("bin"),
    ] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(
        h.tools.join("runner/charter.md"),
        "# Who does what\n\nFixing is ours.\n",
    )
    .unwrap();
    fs::write(h.tools.join("runner/prompt-agy.md"), "AGY NOTE\n").unwrap();
    fs::create_dir_all(h.top.join(".pr-watch")).unwrap();
    let company = serde_json::json!({"repos": [{"name": "orders", "repo": "acme/acme-orders"}], "github_host": "git.acme.test", "jira_site": "https://acme.atlassian.test", "jira_team": "KEY-team", "tickets_dir": "~/tickets"});
    fs::write(h.top.join(".pr-watch/config.json"), company.to_string()).unwrap();
    let now = jiff::Zoned::now()
        .checked_add(24.hours())
        .unwrap()
        .strftime("%Y-%m-%dT%H:%M:%S")
        .to_string();
    fs::write(
        h.tools.join("state/health.json"),
        format!(r#"{{"green":true,"at":"{now}","failing":[],"red_since":null}}"#),
    )
    .unwrap();
    program(&h.top.join("bin/claude"), CLAUDE);
    fs::create_dir_all(h.tools.join("board-window/target/release")).unwrap();
    program(&h.tools.join("board-window/target/release/prw-dev"), OWN);
    program(&h.top.join("bin/security"), SECURITY);
    program(&h.top.join("bin/ant"), ANT);
    program(&h.top.join("bin/agy"), AGY);
    let record = serde_json::json!({"pid": std::process::id(), "name": "pr-watch-dev", "cwd": h.repo, "messagingSocketPath": "/t/dev.sock", "updatedAt": 1});
    fs::create_dir_all(h.top.join(".claude/sessions")).unwrap();
    fs::write(h.top.join(".claude/sessions/1.json"), record.to_string()).unwrap();
    h
}

impl Home {
    fn run(&self, words: &[&str]) -> Output {
        self.run_with(words, &[])
    }

    fn run_with(&self, words: &[&str], more: &[(&str, &str)]) -> Output {
        self.command(words, more).output().unwrap()
    }

    fn command(&self, words: &[&str], more: &[(&str, &str)]) -> Command {
        let mut program = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        program.arg("run").args(words).env(
            "PATH",
            format!("{}:/usr/bin:/bin", self.top.join("bin").display()),
        );
        program
            .env("HOME", &self.top)
            .env("PR_WATCH_TOOLS", &self.tools)
            .env("PR_WATCH_REPO", &self.repo)
            .env("PR_WATCH_WORK", self.top.join("work"));
        program
            .env("OUT", &self.out)
            .env("TOOLS_DIR", &self.tools)
            .env("PRW_DEV", env!("CARGO_BIN_EXE_prw-dev"));
        for name in [
            "LANE",
            "WORKER",
            "WHO",
            "HELD",
            "QUEUE_BY",
            "ANTHROPIC_API_KEY",
            "GEMINI_API_KEY",
            "CLAUDE_CONFIG_DIR",
            "PAGER",
            "GIT_PAGER",
            "NEXTEST_PAGER",
        ] {
            program.env_remove(name);
        }
        program.envs(more.iter().copied());
        program
    }

    fn out(&self, name: &str) -> String {
        fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }

    fn log(&self) -> String {
        fs::read_to_string(self.tools.join("state/queue.log")).unwrap_or_default()
    }
}

fn text(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn a_session_writes_its_end_its_pid_and_its_files() {
    let h = home("end");
    let (repo, end, started) = (
        h.repo.display().to_string(),
        h.top.join("end.json"),
        h.top.join("started"),
    );
    let ran = h.run(&[
        "session",
        "build",
        &repo,
        &end.display().to_string(),
        "Do the task.",
        "--started",
        &started.display().to_string(),
        "--tag",
        "watchdog: ",
        "--pauses",
        "",
    ]);
    assert!(
        ran.status.success(),
        "{}{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    let ended: Value = serde_json::from_str(&fs::read_to_string(&end).unwrap()).unwrap();
    let answer = ended["answer"].as_str().unwrap().to_string();
    let name = answer
        .strip_prefix(&format!("{}/sessions/", h.tools.display()))
        .expect(&answer);
    assert!(
        name.len() == "20261007-104100-build.txt".len() && name.ends_with("-build.txt"),
        "{name}"
    );
    let cut = [
        "limited",
        "fableLimit",
        "offline",
        "login",
        "credit",
        "stopped",
    ]
    .map(|key| ended[key].as_bool());
    assert_eq!(
        (ended["result"].as_str(), cut),
        (Some("READY - build"), [Some(false); 6])
    );
    assert_eq!(
        (
            ended["model"].as_str(),
            ended["limitWait"]["seconds"].as_i64()
        ),
        (Some("sonnet"), Some(1800))
    );
    assert_eq!(text(&started.display().to_string()), format!("{answer}\n"));

    let args = h.out("args");
    assert!(args.starts_with("-p\n# Who does what\n\nFixing is ours.\n\nDo the task.\n\nNothing on the maintainer's screen "), "{args}");
    assert!(args.contains("\n--name\npr-watch-build\n--model\nsonnet\n--permission-mode\nauto\n--effort\nmedium\n") && args.contains("\n--strict-mcp-config\n--mcp-config\n{\"mcpServers\":{}}\n") && args.ends_with("\n--disable-slash-commands\n--tools\nBash,Read,Edit,Write,Agent,ToolSearch,Monitor,TaskStop\n"), "{args}");
    assert!(
        args.contains(&format!(
            "'{}/board-window/target/release/prw-dev' run screenguard",
            h.tools.display()
        )),
        "{args}"
    );
    assert_eq!(h.out("cwd").trim(), repo);
    assert_eq!(
        (h.out("pid"), h.out("own").is_empty()),
        (h.out("own"), false)
    );
    assert_eq!(h.out("own-words"), format!("run\nlive\n{answer}\nbuild\n"));
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=none runner=1 ttl=none\n"
    );
    assert_eq!(h.out("pager"), "pager=cat git=cat nextest=cat\n");

    assert_eq!(
        [
            text(&answer).trim(),
            text(&format!("{answer}.sid")).trim(),
            text(&format!("{answer}.err")).trim()
        ],
        ["READY - build", "s1", "a warning"]
    );
    assert_eq!(
        text(&format!("{answer}.how")),
        "build · sonnet · medium · workflows off\nrunner\n\n"
    );
    assert_eq!(
        text(&format!("{answer}.source")),
        r#"{"source":"claude","step":"subscription","model":"sonnet","effort":"medium","out_till":0}"#
    );
    assert!(!Path::new(&format!("{answer}.pid")).exists());
    let log = h.log();
    let said = log
        .lines()
        .find(|line| line.contains("build session: "))
        .expect(&log);
    assert!(
        said.contains(" watchdog:   build session: READY - build · ")
            && said.ends_with(" · sonnet · medium · workflows off"),
        "{said}"
    );
    assert!(
        String::from_utf8_lossy(&ran.stdout).contains(said),
        "{said}"
    );
}

#[test]
fn a_wrong_call_says_its_usage_and_exits_2() {
    let h = home("wrong");
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    let (repo, end) = (repo.as_str(), end.as_str());
    for words in [
        vec!["session", "build"],
        vec!["session", "build", repo, end, "x", "--nope", "1"],
        vec!["session", "build", repo, end, "x", "--size"],
    ] {
        let ran = h.run(&words);
        assert_eq!(ran.status.code(), Some(2), "{words:?}");
        assert!(String::from_utf8_lossy(&ran.stderr).starts_with("usage: prw-dev run session <label> <folder> <end file> <prompt> [--size S|M|L|XL] [--retry]"), "{words:?}");
    }
    assert!(h.out("args").is_empty() && !Path::new(end).exists());
    let mut loop_gone = Command::new("true").spawn().unwrap();
    let pid = loop_gone.id().to_string();
    loop_gone.wait().unwrap();
    let ran = h.run_with(
        &["session", "build", repo, end, "x"],
        &[("PRW_SESSION_LOOP", &pid)],
    );
    assert_eq!(
        (
            ran.status.code(),
            h.out("args").is_empty(),
            Path::new(end).exists()
        ),
        (Some(1), true, false)
    );
    assert!(!h.tools.join("sessions").exists());
    fs::write(
        h.tools.join("state/holds.json"),
        r#"{"paused":{"app":"2026-10-09T21:04:00"}}"#,
    )
    .unwrap();
    let nowhere = h.top.join("none/end.json").display().to_string();
    let lock = h.tools.join("state/.ship.lock").display().to_string();
    let ran = h.run_with(
        &["session", "fix", repo, &nowhere, "x", "--retry"],
        &[("HELD", &lock)],
    );
    assert_eq!(ran.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&ran.stderr).contains(&nowhere),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(
        h.out("args").contains("\n--model\nopus\n") && h.out("args").contains("\n--effort\nhigh\n")
    );
    let how = fs::read_dir(h.tools.join("sessions"))
        .unwrap()
        .flatten()
        .map(|file| file.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "how"))
        .unwrap();
    assert_eq!(
        fs::read_to_string(how).unwrap(),
        "retry · opus · high · workflows off\nrunner\n\n"
    );
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=none runner=1 ttl=none\n"
    );
    assert_eq!(h.out("pager"), "pager=cat git=cat nextest=cat\n");
    fs::remove_file(h.tools.join("state/holds.json")).unwrap();
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"tools":{"plan":{"model":"opus","effort":"xhigh"},"source":"subscription"}}"#,
    )
    .unwrap();
    let said = |words: &[&str]| String::from_utf8_lossy(&h.run(words).stdout).into_owned();
    assert_eq!(
        [
            said(&["settings", "tools", "--stage", "plan"]),
            said(&["settings", "tools", "--source"])
        ],
        ["opus xhigh off\n", "subscription\n"]
    );
}

#[test]
fn a_session_on_the_api_credit_gets_its_key_and_says_so() {
    let h = home("key");
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(h.tools.join("state/api-key.on"), "x").unwrap();
    order_of(&h, &["api", "subscription"]);
    let ran = h.run_with(
        &["session", "build", &repo, &end, "x"],
        &[("KEYCHAIN", "sk-made-up"), ("ANT_TOKEN", "tok-made-up")],
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=sk-made-up runner=1 ttl=none\n"
    );
    assert_eq!(h.out("token"), "none\n");
    assert!(
        h.log().contains(" session on the API credit (build)\n"),
        "{}",
        h.log()
    );
    let shown = format!(
        "{}{}{}",
        h.log(),
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(!shown.contains("sk-made-up"));
    let ran = h.run(&["session", "fix", &repo, &end, "x"]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=none runner=1 ttl=none\n"
    );
    assert_eq!(h.out("pager"), "pager=cat git=cat nextest=cat\n");
    assert_eq!(h.out("token"), "none\n");
    assert!(h.log().contains(" api key on, but neither the keychain nor the ant sign-in gave one: session starts on the subscription (fix)\n"), "{}", h.log());
}

#[test]
fn a_session_on_the_api_credit_takes_the_ant_sign_in_when_the_keychain_is_empty() {
    let h = home("ant");
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(h.tools.join("state/api-key.on"), "x").unwrap();
    order_of(&h, &["api", "subscription"]);
    let ran = h.run_with(
        &["session", "build", &repo, &end, "x"],
        &[
            ("ANT_TOKEN", "tok-made-up"),
            ("ANTHROPIC_API_KEY", "sk-caller"),
        ],
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=none runner=1 ttl=none\n"
    );
    assert_eq!(h.out("pager"), "pager=cat git=cat nextest=cat\n");
    assert_eq!(h.out("token"), "tok-made-up\n");
    assert!(
        h.log()
            .contains(" session on the API credit, by the ant sign-in (build)\n"),
        "{}",
        h.log()
    );
    let shown = format!(
        "{}{}{}",
        h.log(),
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(!shown.contains("tok-made-up"));
    let ran = h.run_with(
        &["session", "fix", &repo, &end, "x"],
        &[("ANT_TOKEN", "tok-refreshed")],
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(h.out("token"), "tok-refreshed\n");
}

fn order_of(h: &Home, words: &[&str]) {
    let order = serde_json::json!(words);
    fs::write(
        h.tools.join("state/sources.json"),
        serde_json::json!({"plan": order, "build": order, "order_version": 2}).to_string(),
    )
    .unwrap();
}

#[test]
fn the_order_read_over_a_sources_file_that_does_not_parse_carries_why() {
    use prw_dev::session::flags::Flags;

    let h = home("unread-order");
    fs::write(h.tools.join("state/sources.json"), "{").unwrap();
    let w = SessionWorld::at(&h.tools, &h.repo, Flags::default());
    let order = w.order("build");
    let why = order.unread.unwrap_or_default();
    assert!(
        why.starts_with("state/sources.json: does not parse"),
        "{why}"
    );
    on_the_key(&h);
    assert_eq!(w.order("build").unread, None);
}

fn on_the_key(h: &Home) {
    order_of(h, &["antigravity-gemini-api", "subscription"]);
}

struct RefusedRun {
    home: Home,
    end: PathBuf,
    ran: Output,
    before: i64,
    after: i64,
}

fn refused_on_antigravity(name: &str, steps: &[&str], more: &[(&str, &str)]) -> RefusedRun {
    let h = home(name);
    let (repo, end) = (h.repo.display().to_string(), h.top.join("end.json"));
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"build":{"model":"opus","effort":"max"},"source":"order"}}"#,
    )
    .unwrap();
    order_of(&h, steps);
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/api-key.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let mut env = vec![
        ("KEYCHAIN", "sk-made-up"),
        ("GEMINI_KEYCHAIN", "gem-made-up"),
    ];
    env.extend_from_slice(more);
    let before = jiff::Timestamp::now().as_second();
    let ran = h.run_with(
        &[
            "session",
            "build",
            &repo,
            &end.display().to_string(),
            "Do the task.",
        ],
        &env,
    );
    let after = jiff::Timestamp::now().as_second();
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    RefusedRun {
        home: h,
        end,
        ran,
        before,
        after,
    }
}

const ON_THE_KEY: [&str; 2] = ["antigravity-gemini-api", "subscription"];
const ON_THE_SIGN_IN: [&str; 2] = ["antigravity-gemini-subscription", "subscription"];

fn rest_file(h: &Home, source: &str, ending: &str) -> String {
    h.tools
        .join(format!("state/antigravity-{source}-{ending}"))
        .display()
        .to_string()
}

fn assert_rests_around(run: &RefusedRun, source: &str, expected: i64, label: &str) {
    let until: i64 = text(&rest_file(&run.home, source, "until"))
        .trim()
        .parse()
        .unwrap();
    let range = (run.before + expected - 2)..=(run.after + expected + 2);
    assert!(
        range.contains(&until),
        "{label}: until {until} outside {range:?}"
    );
}

fn rests_after_start(run: &RefusedRun, source: &str) -> bool {
    let until: i64 = text(&rest_file(&run.home, source, "until"))
        .trim()
        .parse()
        .unwrap();
    until > run.before
}

#[test]
fn a_refusal_from_the_key_rests_it_an_hour_and_keeps_why() {
    for (name, fixture, why) in [
        ("agy-billing", "agy-refused-billing-stderr.txt", "billing\n"),
        ("agy-rate", "agy-refused-rate-stderr.txt", "rate limit\n"),
    ] {
        let fixture = format!("{}/fixtures/{fixture}", env!("CARGO_MANIFEST_DIR"));
        let run = refused_on_antigravity(name, &ON_THE_KEY, &[("REFUSAL", &fixture)]);
        assert_rests_around(&run, "gemini-api", 3600, name);
        assert_eq!(text(&rest_file(&run.home, "gemini-api", "why")), why);
        assert!(
            run.home
                .log()
                .contains("it goes on at once as a Claude Code session"),
            "{}",
            run.home.log()
        );
    }
}

#[test]
fn a_refusal_on_antigravity_rests_the_key_tells_the_dev_chat_and_goes_on_as_claude() {
    let run = refused_on_antigravity("agy", &ON_THE_KEY, &[]);
    let (h, end, ran) = (&run.home, &run.end, &run.ran);
    let settings = r#"settings={"modelProvider":"gemini"}"#;
    assert_eq!(
        h.out("agy"),
        format!("gemini-4-neon low key=gem-made-up api=none {settings}\n")
    );
    assert_eq!(
        h.out("agy-prompt").trim(),
        prw_core::cli::Cli::Agy.provider().info().opening.unwrap()
    );
    assert!(
        h.out("agy-task").starts_with("# Who does what")
            && h.out("agy-task").ends_with("\n\nAGY NOTE\n"),
        "{}",
        h.out("agy-task")
    );
    assert!(h.out("args").starts_with("-p\nA first session stopped partway: look at the folder's state, then go on.\n\n# Who does what\n\nFixing is ours.\n\nDo the task.\n\n") && !h.out("args").contains("--resume"), "{}", h.out("args"));
    let ended: Value = serde_json::from_str(&fs::read_to_string(end).unwrap()).unwrap();
    assert_eq!(ended["result"], "READY - build");
    assert_rests_around(&run, "gemini-api", 2 * 3600 + 49 * 60 + 28, "agy");
    assert_eq!(text(&rest_file(h, "gemini-api", "why")), "rate limit\n");
    let until: i64 = text(&rest_file(h, "gemini-api", "until"))
        .trim()
        .parse()
        .unwrap();
    for gone in [
        "antigravity-until",
        "antigravity-gemini-until",
        "antigravity-argon-until",
        "antigravity-key-until",
        "antigravity-gemini-api-misses",
        "antigravity-claude-subscription-until",
        "antigravity-gemini-subscription-until",
        "antigravity-claude-api-until",
    ] {
        assert!(!h.tools.join("state").join(gone).exists(), "{gone}");
    }
    let log = h.log();
    for said in [
        "  Antigravity Gemini API refused: AGY_ERROR: {\"short_error\":\"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 2h49m28s.\"} \u{b7} back ",
        "  build session: Antigravity stopped partway: it goes on at once as a Claude Code session\n",
        "  build session: READY - build \u{b7} ",
    ] {
        assert!(log.contains(said), "{said}: {log}");
    }
    assert!(!log.contains("gemini-4-argon"), "{log}");
    assert!(!log.contains("cut off"), "{log}");
    assert!(
        !h.out.join("agy-usage").exists(),
        "nothing reads the plan's quota"
    );
    assert_eq!(h.out("tell"), "", "nothing is sent to a chat");
    let source = fs::read_dir(h.tools.join("sessions"))
        .unwrap()
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "source"));
    let mut sources: Vec<String> = source
        .map(|path| fs::read_to_string(path).unwrap())
        .collect();
    sources.sort();
    assert!(
        sources.contains(&format!(
            r#"{{"source":"claude","step":"subscription","model":"opus","effort":"max","out_till":{until}}}"#
        )),
        "{sources:?}"
    );

    let user = std::env::var("USER").unwrap_or_default();
    assert_eq!(
        h.out("security")
            .lines()
            .filter(|line| line.contains("prw-gemini-api-key"))
            .count(),
        1,
        "{}",
        h.out("security")
    );
    assert!(
        h.out("security").contains(&format!(
            "find-generic-password -s prw-gemini-api-key -a {user} -w"
        )),
        "{}",
        h.out("security")
    );
    assert_eq!(h.out("gemini"), "none\n", "Claude Code gets no Gemini key");
    let asked = h.out("agy-args");
    assert!(
        asked.contains("\n--settings\n{\"modelProvider\":\"gemini\"}\n")
            && !asked.contains("gem-made-up"),
        "{asked}"
    );
    let mut kept = String::from_utf8_lossy(&ran.stdout).into_owned()
        + &String::from_utf8_lossy(&ran.stderr)
        + &h.log();
    for file in fs::read_dir(h.tools.join("sessions")).unwrap().flatten() {
        kept += &fs::read_to_string(file.path()).unwrap_or_default();
    }
    assert!(!kept.contains("gem-made-up"), "{kept}");
}

#[test]
fn a_line_of_agys_stderr_with_the_key_is_cut_and_the_sign_in_settings_stay() {
    let h = home("agy-leak");
    on_the_key(&h);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"order"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let own = h.top.join(".gemini/antigravity-cli");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("settings.json"), r#"{"telemetryEnabled": false}"#).unwrap();
    let before = fs::metadata(own.join("settings.json"))
        .unwrap()
        .modified()
        .unwrap();
    let ran = h.run_with(
        &["session", "build", &repo, &end, "Do the task."],
        &[("GEMINI_KEYCHAIN", "gem-made-up"), ("LEAK", "1")],
    );
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert!(h.out("agy").contains("key=gem-made-up"), "{}", h.out("agy"));
    let errs: Vec<String> = fs::read_dir(h.tools.join("sessions"))
        .unwrap()
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "err"))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect();
    assert!(
        errs.iter()
            .any(|err| err.contains("agy: the key *** was refused\n")),
        "{errs:?}"
    );
    assert!(
        errs.iter().all(|err| !err.contains("gem-made-up")),
        "{errs:?}"
    );
    assert_eq!(
        fs::read_to_string(own.join("settings.json")).unwrap(),
        r#"{"telemetryEnabled": false}"#
    );
    assert_eq!(
        fs::metadata(own.join("settings.json"))
            .unwrap()
            .modified()
            .unwrap(),
        before
    );
    assert_eq!(
        fs::read_dir(&own).unwrap().count(),
        1,
        "no other file is made there"
    );
}

const SIGNED_IN: &str = r#"#!/bin/sh
mkdir -p "$HOME/.gemini/antigravity-cli/log"
printf 'Print mode: conversation=c-1, sending message\nauthMethod=consumer\n' > "$HOME/.gemini/antigravity-cli/log/cli-1.log"
echo '{"event":"init","conversation_id":"c-1"}'
exit 3
"#;

fn on_the_google_log(name: &str, key: bool) -> (Home, Output) {
    let h = home(name);
    if key {
        on_the_key(&h);
    } else {
        order_of(&h, &["antigravity-gemini-subscription", "subscription"]);
    }
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"order"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    program(&h.top.join("bin/agy"), SIGNED_IN);
    let ran = h.run_with(
        &["session", "build", &repo, &end, "Do the task."],
        &[("GEMINI_KEYCHAIN", "gem-made-up")],
    );
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    (h, ran)
}

#[test]
fn a_run_on_the_google_sign_in_turns_antigravity_off_on_the_key_and_says_so() {
    let (h, _) = on_the_google_log("agy-signedin", true);
    let said = "Antigravity Gemini API ran on the Google sign-in";
    assert!(
        !Masters::of(&h.tools.join("state")).is_on(GEMINI_API),
        "{}",
        h.log()
    );
    assert!(h.log().contains(said), "{}", h.log());
    assert!(
        h.tools.join("state/antigravity-off.json").exists(),
        "the reason is saved for the Sources card"
    );
    assert_eq!(h.out("tell"), "", "nothing is sent to a chat");
    assert!(!h.tools.join("state/antigravity-gemini-api-until").exists());
    assert!(!h.out("args").is_empty(), "Claude Code took the task");
}

#[test]
fn a_run_on_the_google_sign_in_leaves_antigravity_on_when_the_sign_in_is_the_way() {
    let (h, _) = on_the_google_log("agy-signin-log", false);
    assert!(
        Masters::of(&h.tools.join("state")).is_on(GEMINI_API),
        "{}",
        h.log()
    );
    assert!(!h.tools.join("state/antigravity-off.json").exists());
    assert!(!h.log().contains("ran on the Google sign-in"));
    assert_eq!(h.out("tell"), "");
}

#[test]
fn on_the_sign_in_agy_starts_with_no_key_and_no_settings_and_a_refusal_rests_until_it_names() {
    let run = refused_on_antigravity("agy-signin", &ON_THE_SIGN_IN, &[]);
    let h = &run.home;
    assert_eq!(
        h.out("agy"),
        "gemini-4-neon medium key=none api=none settings=none\n"
    );
    let asked = h.out("agy-args");
    assert!(
        !asked.contains("--settings") && !asked.contains("gem-made-up"),
        "{asked}"
    );
    assert!(
        !h.out("security").contains("prw-gemini-api-key"),
        "the key is never read: {}",
        h.out("security")
    );
    assert_rests_around(
        &run,
        "gemini-subscription",
        2 * 3600 + 49 * 60 + 28,
        "agy-signin",
    );
    for other in [
        "gemini-api-until",
        "claude-subscription-until",
        "claude-api-until",
    ] {
        assert!(
            !h.tools.join(format!("state/antigravity-{other}")).exists(),
            "{other}"
        );
    }
}

#[test]
fn a_refusal_on_the_gemini_subscription_rests_its_own_file_and_the_claude_subscription_step_still_runs(
) {
    let steps = [
        "antigravity-gemini-subscription",
        "antigravity-claude-subscription",
        "subscription",
    ];
    let run = refused_on_antigravity("agy-two-sources", &steps, &[]);
    let h = &run.home;
    let ran = h.out("agy");
    let calls: Vec<&str> = ran.lines().collect();
    assert_eq!(calls.len(), 2, "{ran}");
    assert!(calls[0].starts_with("gemini-"), "{ran}");
    assert!(calls[1].starts_with("claude-"), "{ran}");
    assert!(rests_after_start(&run, "gemini-subscription"));
    assert!(rests_after_start(&run, "claude-subscription"));
    assert!(
        !h.tools.join("state/antigravity-gemini-api-until").exists(),
        "the Gemini API source was not in the order and did not rest"
    );
    assert!(
        h.log()
            .contains("  Antigravity Gemini subscription refused: "),
        "{}",
        h.log()
    );
}

#[test]
fn with_no_key_in_the_keychain_the_antigravity_step_is_dropped_and_one_line_says_so() {
    let h = home("agy-nokey");
    on_the_key(&h);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"order"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let ran = h.run(&["session", "build", &repo, &end, "Do the task."]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy"), "", "agy never started");
    assert!(!h.out("args").is_empty(), "Claude Code took the task");
    let line =
        "  build session: Antigravity Gemini API has no key in the keychain, so it is skipped";
    assert_eq!(h.log().matches(line).count(), 1, "{}", h.log());
}

#[test]
fn job_fix_retry_and_queue_add_read_their_per_source_cells() {
    let h = home("per-source-cells");
    order_of(&h, &ON_THE_SIGN_IN);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    fs::write(
        h.tools.join("state/sessions.json"),
        serde_json::json!({
            "groom": {"sources": {"antigravity-gemini-subscription": {"model": "gemini-4-neon", "effort": "high"}}},
            "retry": {"sources": {"antigravity-gemini-subscription": {"model": "gemini-4-neon", "effort": "high"}}},
            "queue-add": {"sources": {"antigravity-gemini-subscription": {"model": "gemini-4-neon", "effort": "low"}}},
            "bySize": {
                "antigravity-gemini-subscription": {
                    "build": {"M": {"model": "gemini-4-neon", "effort": "medium"}}
                }
            }
        })
        .to_string(),
    )
    .unwrap();
    let ok_agy = r#"#!/bin/sh
model=""
effort=""
last=""
for word; do
  [ "$last" = "--model" ] && model=$word
  [ "$last" = "--effort" ] && effort=$word
  last=$word
done
printf '%s %s\n' "$model" "$effort" > "$OUT/agy"
echo '{"event":"init","conversation_id":"c-ok"}'
echo '{"event":"result","result":{"response":"READY - ok","usage":{"total_tokens":10}}}'
"#;
    program(&h.top.join("bin/agy"), ok_agy);
    let ran = h.run(&["session", "groom", &repo, &end, "Groom the queue."]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy").trim(), "gemini-4-neon high");
    let ran = h.run(&[
        "session",
        "fix",
        &repo,
        &end,
        "Fix the build.",
        "--size",
        "M",
    ]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy").trim(), "gemini-4-neon medium");
    let ran = h.run(&[
        "session",
        "build",
        &repo,
        &end,
        "Retry the build.",
        "--retry",
    ]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy").trim(), "gemini-4-neon high");
    let ran = h.run(&["session", "queue-add", &repo, &end, "Check overlap."]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy").trim(), "gemini-4-neon low");
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: it reads the process table as the Mac shows it"
)]
fn what_a_session_left_running_in_its_folder_is_ended_and_said_once() {
    use prw_dev::ship::leftovers::{Leftovers, Proc};
    let proc_of = |pid: i32, ppid: i32, command: &str, cwd: &str| Proc {
        pid,
        ppid,
        command: command.into(),
        cwd: cwd.into(),
    };
    let procs = [
        proc_of(5, 1, "cargo test", "/w/rust/rust"),
        proc_of(6, 1, "/w/rust/target/debug/x", "/"),
        proc_of(7, 99, "cargo test", "/w/rust"),
        proc_of(8, 1, "prw", "/w/rust-other"),
        proc_of(9, 1, "x", "/w/rust"),
    ];
    assert_eq!(
        Leftovers(Vec::from(procs)).leftover("/w/rust", 9),
        [5, 6, 7]
    );
    let procs = [
        proc_of(5, 1, "/bin/zsh -c loop", "/w/work/testfix"),
        proc_of(6, 99, "zsh", "/w/work/testfix"),
        proc_of(7, 1, "tmux: server", "/w/work/x"),
        proc_of(8, 1, "zsh", "/w/dev"),
    ];
    assert_eq!(Leftovers(Vec::from(procs)).orphans("/w/work", 1), [5]);
    let procs = [
        proc_of(
            5,
            1,
            "agy -p Run prw-dev run ship in /w/work/tools",
            "/w/work/tools",
        ),
        proc_of(6, 1, "/h/bin/prw-dev run loop", "/w/work/tools"),
        proc_of(
            7,
            1,
            "/h/bin/pr-watch-session pr-watch-tools-runner",
            "/w/work/tools",
        ),
        proc_of(8, 1, "tmux: server", "/w/work/tools"),
        proc_of(9, 1, "agy -p text", "/w/other/tools"),
    ];
    assert_eq!(Leftovers(Vec::from(procs)).orphans("/w/work", 1), [5]);
    assert_eq!(
        [
            Leftovers::ended_line(3, "rust build session"),
            Leftovers::ended_line(0, "x")
        ],
        ["  ended 3 leftover processes of the rust build session", ""]
    );

    let h = home("leftovers");
    let other = h.top.join("other");
    fs::create_dir_all(&other).unwrap();
    let left = Command::new("sh")
        .args(["-c", "sleep 60 >/dev/null 2>&1 & echo ok"])
        .current_dir(&h.repo)
        .output()
        .unwrap();
    let mut loops = Command::new("zsh")
        .args(["-c", "while :; do :; done"])
        .current_dir(&h.repo)
        .spawn()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&left.stdout), "ok\n");
    let mut stays = Command::new("sleep")
        .arg("60")
        .current_dir(&other)
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(
        Leftovers::end(&h.repo, "rust build session", &h.tools),
        "  ended 2 leftover processes of the rust build session"
    );
    assert!(loops.wait().is_ok());
    assert_eq!(Leftovers::end(&h.repo, "rust build session", &h.tools), "");
    assert!(stays.try_wait().unwrap().is_none());
    assert_eq!(Leftovers::end(&h.tools, "tools session", &h.tools), "");
    stays.kill().unwrap();
    let _ = stays.wait();
}

#[test]
fn an_empty_key_read_is_not_kept_the_next_look_asks_the_keychain_again() {
    let h = home("agy-reread");
    on_the_key(&h);
    program(&h.top.join("bin/security"), "#!/bin/sh\nif [ -f \"$OUT/asked\" ]; then echo gem-made-up; else touch \"$OUT/asked\"; exit 44; fi\n");
    std::env::set_var(
        "PATH",
        format!("{}:/usr/bin:/bin", h.top.join("bin").display()),
    );
    std::env::set_var("OUT", &h.out);
    let cache = h.tools.join("state/agy-models.json");
    fs::write(&cache, r#"{"at":5,"err":"","models":[]}"#).unwrap();
    let world = SessionWorld::at(&h.tools, &h.repo, ErrorsWorld::flags());
    let step = Step::Agy(Pool::Gemini, Way::Api);
    assert!(!world.agy_key(&step), "the first read gave none");
    let marked: Value = serde_json::from_str(&text(&cache.display().to_string())).unwrap();
    assert_eq!(marked["at"], 0, "the model list is read again");
    assert!(
        world.agy_key(&step),
        "the next look asks again, and the key is there"
    );
}

#[test]
fn an_agy_stage_writes_its_guard_hooks_and_removes_the_folder_after() {
    let h = home("agy-guard");
    order_of(&h, &ON_THE_SIGN_IN);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"antigravity"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let probe = r#"#!/bin/sh
last=""
for word; do
  [ "$last" = "--add-dir" ] && guard_dir=$word
  last=$word
done
printf '%s\n' "$guard_dir" > "$OUT/guard-dir"
printf '%s\n' "${PRW_SCREENGUARD_CLI-none}" > "$OUT/guard-cli"
[ -f "$guard_dir/.agents/hooks.json" ] && cp "$guard_dir/.agents/hooks.json" "$OUT/hooks.json"
[ -f "$guard_dir/task.txt" ] && (stat -c '%a' "$guard_dir/task.txt" 2>/dev/null || stat -f '%Lp' "$guard_dir/task.txt") > "$OUT/task-mode"
"$PRW_DEV" run stage-task "$guard_dir" > "$OUT/stage-task.json"
echo '{"event":"init","conversation_id":"c-guard"}'
echo '{"event":"result","result":{"response":"READY - build","usage":{"total_tokens":10}}}'
"#;
    program(&h.top.join("bin/agy"), probe);
    let ran = h.run(&["session", "build", &repo, &end, "Do the task."]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    let guard_dir = h.out("guard-dir").trim().to_string();
    assert!(!guard_dir.is_empty(), "expected --add-dir on agy");
    assert_eq!(h.out("guard-cli").trim(), "agy");
    assert_eq!(h.out("task-mode").trim(), "600");
    let hooks_text = h.out("hooks.json");
    assert!(
        hooks_text.contains("prw-dev' run screenguard")
            && hooks_text.contains(&h.tools.display().to_string()),
        "{hooks_text}"
    );
    let hooks: Value = serde_json::from_str(&hooks_text).unwrap();
    assert_eq!(hooks["prw"]["PreToolUse"][0]["matcher"], "*");
    assert_eq!(hooks["prw"]["PreInvocation"][0]["type"], "command");
    assert!(
        hooks["prw"]["PreInvocation"][0]["command"]
            .as_str()
            .unwrap_or("")
            .contains("run stage-task"),
        "{hooks_text}"
    );
    assert!(
        !Path::new(&guard_dir).exists(),
        "guard folder must be removed after the stage: {guard_dir}"
    );
}

#[test]
fn deaf_agy_stage_never_gets_the_task_and_starts_again_with_hooks() {
    let h = home("agy-deaf-retry");
    order_of(&h, &ON_THE_SIGN_IN);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"antigravity"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let script = r#"#!/bin/sh
[ "$2" = "/usage" ] && exit 3
last=""
for word; do
  [ "$last" = "--add-dir" ] && guard_dir=$word
  last=$word
done
if [ ! -f "$OUT/seen" ]; then
  echo 1 > "$OUT/seen"
  printf '%s\n' "$@" > "$OUT/run1-args"
  echo '{"event":"init","conversation_id":"c-deaf"}' | tee "$OUT/run1-out"
  echo '{"event":"result","result":{"response":"ready","usage":{"total_tokens":5}}}' | tee -a "$OUT/run1-out"
  exit 0
fi
"$PRW_DEV" run stage-task "$guard_dir" > "$OUT/run2-hook.json"
echo '{"event":"init","conversation_id":"c-good"}'
echo '{"event":"result","result":{"response":"READY - build","usage":{"total_tokens":10}}}'
"#;
    program(&h.top.join("bin/agy"), script);
    let ran = h.run(&["session", "build", &repo, &end, "SECRET STAGE TASK"]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert!(!h.out("run1-args").contains("SECRET STAGE TASK"));
    assert!(!h.out("run1-out").contains("SECRET STAGE TASK"));
    let hook: Value = serde_json::from_str(&h.out("run2-hook.json")).unwrap();
    let injected = hook["injectSteps"][0]["userMessage"].as_str().unwrap_or("");
    assert!(injected.contains("SECRET STAGE TASK"), "{hook}");
    let ended: Value = serde_json::from_str(&text(&end)).unwrap();
    assert_eq!(ended["result"], "READY - build");
    let log = h.log();
    let retry_lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("its hooks were not loaded: it is started again"))
        .collect();
    assert_eq!(
        retry_lines.len(),
        1,
        "expected 1 deaf retry line in log:\n{log}"
    );
    assert!(
        retry_lines[0]
            .ends_with("  build session: its hooks were not loaded: it is started again (1 of 2)"),
        "{}",
        retry_lines[0]
    );
}

#[test]
fn agy_stage_task_is_handed_over_once_byte_whole_across_multiple_pre_invocations() {
    let h = home("agy-task-once");
    order_of(&h, &ON_THE_SIGN_IN);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"antigravity"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let script = r#"#!/bin/sh
[ "$2" = "/usage" ] && exit 3
last=""
for word; do
  [ "$last" = "--add-dir" ] && guard_dir=$word
  last=$word
done
"$PRW_DEV" run stage-task "$guard_dir" > "$OUT/hook1.json"
"$PRW_DEV" run stage-task "$guard_dir" > "$OUT/hook2.json"
"$PRW_DEV" run stage-task "$guard_dir" > "$OUT/hook3.json"
echo '{"event":"init","conversation_id":"c-once"}'
echo '{"event":"result","result":{"response":"READY - build","usage":{"total_tokens":10}}}'
"#;
    program(&h.top.join("bin/agy"), script);
    let mut big_task = String::from("/slash-first\nline \"two\" 'three' $VAR `tick`\n");
    while big_task.len() < 52_000 {
        big_task.push_str("0123456789abcdef \"q\" 's' $HOME\n");
    }
    let ran = h.run(&["session", "build", &repo, &end, &big_task]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    let h1: Value = serde_json::from_str(&h.out("hook1.json")).unwrap();
    let h2: Value = serde_json::from_str(&h.out("hook2.json")).unwrap();
    let h3: Value = serde_json::from_str(&h.out("hook3.json")).unwrap();
    let msg = h1["injectSteps"][0]["userMessage"].as_str().unwrap_or("");
    assert!(msg.contains(&big_task), "byte-whole task missing");
    assert_eq!(h2, serde_json::json!({}));
    assert_eq!(h3, serde_json::json!({}));
}

#[test]
fn a_resumed_agy_stage_recreates_the_same_guard_folder() {
    use prw_dev::session::flags::Flags;
    use prw_dev::session::sessions::Sessions;
    use prw_dev::session::world::Real;

    let h = home("agy-guard-reuse");
    let w = Real::at(&h.tools, &h.repo, Flags::default());
    let first = w.agy_guard_dir("/t/20261213-010000-build.txt", "", "first task");
    assert!(Path::new(&first).join(".agents/hooks.json").is_file());
    assert!(Path::new(&first).join("task.txt").is_file());
    w.agy_guard_drop(&first);
    assert!(!Path::new(&first).exists());
    let second = w.agy_guard_dir("/t/20261213-020000-build.txt", &first, "second task");
    assert_eq!(second, first);
    assert!(Path::new(&second).join(".agents/hooks.json").is_file());
    assert!(Path::new(&second).join("task.txt").is_file());
    w.agy_guard_drop(&second);
    assert!(!Path::new(&second).exists());
}

#[test]
fn a_held_antigravity_runner_waits_instead_of_falling_back_to_claude() {
    let h = home("agy-held-wait");
    order_of(&h, &ON_THE_SIGN_IN);
    let (repo, end) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
    );
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"source":"antigravity"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let until = jiff::Timestamp::now().as_second() + 3600;
    fs::write(
        h.tools.join("state/antigravity-gemini-subscription-until"),
        format!("{until}\n"),
    )
    .unwrap();
    let lock = h.top.join("held.lock").display().to_string();
    let ran = h.run_with(
        &["session", "build", &repo, &end, "Do the task."],
        &[("HELD", &lock)],
    );
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy"), "", "resting Antigravity must not start");
    assert_eq!(
        h.out("args"),
        "",
        "held Antigravity must not fall back to Claude"
    );
    let got: Value = serde_json::from_str(&text(&end)).unwrap();
    assert_eq!(got["result"], "WAITS for a source");
}

fn build_in(h: &Home, more: &[(&str, &str)]) -> String {
    let (repo, end, started) = (
        h.repo.display().to_string(),
        h.top.join("end.json").display().to_string(),
        h.top.join("started").display().to_string(),
    );
    let ran = h.run_with(
        &[
            "session",
            "build",
            &repo,
            &end,
            "Do the task.",
            "--started",
            &started,
            "--tag",
            "watchdog: ",
            "--pauses",
            "",
        ],
        more,
    );
    assert!(ran.status.success(), "{}", h.log());
    h.out("env")
}

#[test]
fn a_lane_set_to_5m_gives_its_claude_session_that_cache_time() {
    let h = home("ttl-set");
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"app":{"cache-ttl":"5m"}}"#,
    )
    .unwrap();
    let env = build_in(&h, &[]);
    assert!(env.contains("ttl=5m"), "{env}");
}

#[test]
fn a_lane_not_set_keeps_the_runners_cache_time_out_of_its_session() {
    let h = home("ttl-unset");
    let env = build_in(&h, &[("CLAUDE_CODE_PROMPT_CACHE_TTL", "1h")]);
    assert!(env.contains("ttl=none"), "{env}");
}

const SLOW: &str = r#"#!/bin/sh
sleep 300 &
echo $! > "$OUT/kid"
echo $$ > "$OUT/own"
wait
"#;

fn gone(pid: i32) -> bool {
    let ends = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while std::time::Instant::now() < ends {
        if unsafe { libc::kill(pid, 0) } != 0 {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

fn pid_in(h: &Home, name: &str) -> i32 {
    let ends = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < ends {
        if let Ok(pid) = h.out(name).trim().parse() {
            return pid;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{name} never written");
}

#[test]
fn a_runner_ended_from_outside_ends_its_session_and_all_below_it_and_says_so() {
    for (signal, name) in [(libc::SIGTERM, "SIGTERM"), (libc::SIGHUP, "SIGHUP")] {
        let h = home(&format!("outside-{}", name.to_lowercase()));
        program(&h.top.join("bin/claude"), SLOW);
        let (repo, end, started) = (
            h.repo.display().to_string(),
            h.top.join("end.json").display().to_string(),
            h.top.join("started").display().to_string(),
        );
        let mut runner = h
            .command(
                &[
                    "session",
                    "build",
                    &repo,
                    &end,
                    "Do it.",
                    "--started",
                    &started,
                    "--tag",
                    "tools: ",
                    "--pauses",
                    "",
                ],
                &[],
            )
            .spawn()
            .unwrap();
        let (own, kid) = (pid_in(&h, "own"), pid_in(&h, "kid"));

        unsafe { libc::kill(runner.id().cast_signed(), signal) };
        let code = runner.wait().unwrap().code();

        assert_eq!(code, Some(128 + signal), "{name}");
        assert!(gone(own), "{name}: the session lives");
        assert!(gone(kid), "{name}: what the session started lives");
        let left: Vec<PathBuf> = fs::read_dir(h.tools.join("sessions"))
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        assert!(
            !left
                .iter()
                .any(|f| f.extension().is_some_and(|e| e == "pid")),
            "{name}: a session's number is left behind: {left:?}"
        );
        let log = h.log();
        assert!(
            log.contains(&format!(
                "tools: ended by {name} from outside: its build session {own} ended too"
            )),
            "{log}"
        );
    }
}

const PLAN_GONE: &str = r#"#!/bin/sh
echo '{"type":"system","subtype":"init","session_id":"s1","model":"claude-opus-5-5"}'
echo '{"type":"result","subtype":"success","is_error":true,"result":"Claude Code can\u0027t use your Claude subscription, usually because your plan has ended","session_id":"s1"}'
exit 1
"#;

#[test]
fn a_claude_refusal_rests_the_subscription_an_hour_and_antigravity_goes_on() {
    let h = home("claude-refused");
    program(&h.top.join("bin/claude"), PLAN_GONE);
    order_of(&h, &["subscription", "antigravity-gemini-api"]);
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let (repo, end) = (h.repo.display().to_string(), h.top.join("end.json"));
    h.run_with(
        &[
            "session",
            "build",
            &repo,
            &end.display().to_string(),
            "Do the task.",
            "--over",
            &h.out.join("agy").display().to_string(),
        ],
        &[("GEMINI_KEYCHAIN", "gem-made-up")],
    );
    let rest = |ending: &str| {
        let file = h.tools.join(format!("state/subscription-{ending}"));
        text(&file.display().to_string())
    };
    let until: i64 = rest("until").trim().parse().unwrap();
    let ahead = until - jiff::Timestamp::now().as_second();
    assert!((ahead - 3600).abs() < 120, "{ahead}: {}", h.log());
    assert_eq!(rest("why"), "plan or sign-in\n");
    assert!(!h.tools.join("state/login-failed").exists());
    assert!(h.out("agy").starts_with("gemini-4-neon"), "{}", h.log());
}
