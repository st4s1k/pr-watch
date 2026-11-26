// One runner session run for real (`prw-dev run session`, src/session/world.rs and cmd.rs) in a temp tools folder, with
// stand-ins for claude first on PATH and for the program in the tools folder: its end file as JSON, claude's pid in its
// answer's .pid while it runs, its stream through `prw-dev run live` under the same parent (the stand-in hands it to the
// real program), its prompt after the charter with the screen rule,
// its environment, its files and its line in queue.log. A wrong call says its usage;
// a session whose loop is gone starts nothing; one on the API credit gets its key (a stand-in for the keychain) and says so;
// Antigravity refusing rests each pool, tells the dev chat and goes on as Claude. Never the live folder, a real claude, a real
// agy or the keychain. What a session left running in its folder is ended. Ported from runner/ts/tests/sessionreal.test.mjs,
// apikey.test.mjs and leftovers.test.mjs.
use prw_dev::errors::world::Real as ErrorsWorld;
use prw_dev::session::world::Real as SessionWorld;
use prw_dev::session::World as _;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A stand-in for claude: its words, its folder, the pid file that names it and its environment kept in $OUT, then Claude
/// Code's stream with a result line, and one line on stderr. As the messenger (a word to the dev chat) it keeps its task in
/// $OUT/tell and says SENT
const CLAUDE: &str = r#"#!/bin/sh
case "$2" in "You are pr-watch's messenger"*) printf '%s\n' "$2" >> "$OUT/tell"; echo SENT; exit 0 ;; esac
printf '%s\n' "$@" > "$OUT/args"
pwd > "$OUT/cwd"
for look in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
  cat "$TOOLS_DIR"/sessions/*.pid > "$OUT/pid" 2>/dev/null && [ -s "$OUT/pid" ] && break
  sleep 0.1
done
echo $$ > "$OUT/own"
echo "who=$WHO fold=$QUEUE_NO_FOLD incremental=$CARGO_INCREMENTAL tools=${PR_WATCH_TOOLS-none} held=${HELD-none} key=${ANTHROPIC_API_KEY-none}" > "$OUT/env"
echo "${ANTHROPIC_AUTH_TOKEN-none}" > "$OUT/token"
echo "${GEMINI_API_KEY-none}" > "$OUT/gemini"
echo '{"type":"system","subtype":"init","session_id":"s1","model":"claude-opus-5-5"}'
echo '{"type":"result","result":"READY - build","session_id":"s1"}'
echo "a warning" >&2
"#;

/// A stand-in for the tools folder's own program: it keeps its words in $OUT and hands them to the real program
const OWN: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$OUT/own-words"
exec "$PRW_DEV" "$@"
"#;

/// A stand-in for the keychain: its words kept in $OUT, then $KEYCHAIN (the API credit's key) or $GEMINI_KEYCHAIN (the Gemini
/// key) is what it gives, none when empty
const SECURITY: &str = r#"#!/bin/sh
echo "$*" >> "$OUT/security"
case "$*" in
  *prw-gemini-api-key*) [ -n "$GEMINI_KEYCHAIN" ] || exit 44; echo "$GEMINI_KEYCHAIN" ;;
  *) [ -n "$KEYCHAIN" ] || exit 44; echo "$KEYCHAIN" ;;
esac
"#;

/// A stand-in for the ant CLI: `ant auth print-credentials --access-token` gives $ANT_TOKEN (the access token, refreshed by
/// ant itself), or fails as a profile that is not signed in; any other words fail
const ANT: &str = r#"#!/bin/sh
[ "$*" = "auth print-credentials --access-token" ] && [ -n "$ANT_TOKEN" ] || exit 1
echo "$ANT_TOKEN"
"#;

/// A stand-in for agy: its model, its last word (the effort), the keys it got and its --settings kept in $OUT, its words in
/// agy-args, then (when $LEAK is set) a line that holds the Gemini key and a real refusal's words (2026-10-30), exit 3. The
/// quota read the session makes first (`agy -p /usage`, df2f25311) is no model call: not kept
const AGY: &str = r#"#!/bin/sh
[ "$2" = "/usage" ] && exit 3
for word; do [ "$last" = "--model" ] && model=$word; [ "$last" = "--settings" ] && settings=$word; last=$word; done
echo "$model $last key=${GEMINI_API_KEY-none} api=${ANTHROPIC_API_KEY-none} settings=${settings-none}" >> "$OUT/agy"
printf '%s\n' "$@" >> "$OUT/agy-args"
printf '%s\n' "$2" > "$OUT/agy-prompt"
[ -n "$LEAK" ] && echo "agy: the key $GEMINI_API_KEY was refused" >&2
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

/// A temp tools folder with its charter and a green health check, a folder for the session, the stand-ins, and the dev chat's
/// record in the home's Claude folder: a live session in the clone (this test's own pid)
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
    let now = jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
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
    let record = serde_json::json!({"pid": std::process::id(), "name": "a-topic", "cwd": h.repo, "messagingSocketPath": "/t/dev.sock", "updatedAt": 1});
    fs::create_dir_all(h.top.join(".claude/sessions")).unwrap();
    fs::write(h.top.join(".claude/sessions/1.json"), record.to_string()).unwrap();
    h
}

impl Home {
    /// `prw-dev run <words>` as a loop of the feature runner starts it, in this home
    fn run(&self, words: &[&str]) -> Output {
        self.run_with(words, &[])
    }

    /// The same, with more in its environment (HELD: the lock its caller holds)
    fn run_with(&self, words: &[&str], more: &[(&str, &str)]) -> Output {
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
            "BUILDER",
            "WHO",
            "HELD",
            "QUEUE_BY",
            "ANTHROPIC_API_KEY",
            "GEMINI_API_KEY",
            "CLAUDE_CONFIG_DIR",
        ] {
            program.env_remove(name);
        }
        program.envs(more.iter().copied());
        program.output().unwrap()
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
    assert_eq!(text(&started.display().to_string()), format!("{answer}\n")); // its caller finds the session by it

    // claude ran in the folder with its prompt after the charter, its pid in the answer's .pid while it ran, live beside it
    let args = h.out("args");
    assert!(args.starts_with("-p\n# Who does what\n\nFixing is ours.\n\nDo the task.\n\nNothing on the maintainer's screen "), "{args}");
    assert!(args.contains("\n--name\npr-watch-build\n--model\nsonnet\n--permission-mode\nauto\n--effort\nmedium\n") && args.contains("\n--strict-mcp-config\n--mcp-config\n{\"mcpServers\":{}}\n"), "{args}");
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
    ); // Pause and Stop end it by that pid
    assert_eq!(h.out("own-words"), format!("run\nlive\n{answer}\nbuild\n"));
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=none\n"
    ); // a loop's own: no tools folder, no lock, no key

    // its files: the answer and its session id by live, how and where it ran, its stderr; the pid file gone after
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
    ); // no runner's own Pause holds it
    assert_eq!(
        text(&format!("{answer}.source")),
        r#"{"source":"claude","model":"sonnet","effort":"medium","out_till":0}"#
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
    ); // on the tmux pane too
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
    assert!(h.out("args").is_empty() && !Path::new(end).exists()); // no claude started
                                                                   // the loop that started it is gone: it ends before it starts claude, with no end written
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
    assert!(!h.tools.join("sessions").exists()); // and leaves no file of a session that never ran
                                                 // an end that cannot be written is said: exit 1. This one holds the ship lock (a fix in a push), so it finishes first: its
                                                 // runner's own Pause does not hold it, and it is no runner's to pause (the third line of its .how)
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
    ); // a retry: Opus, high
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
        "who=the runner fold=1 incremental=0 tools=none held=none key=none\n"
    ); // the lock is not claude's to know
    fs::remove_file(h.tools.join("state/holds.json")).unwrap();
    // the settings tool prints the lane's line, or its source alone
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
    fs::write(h.tools.join("state/api-key.on"), "x").unwrap(); // a lane runs on the API credit till set, while its switch is on
                                                               // the keychain's key wins, though ant is signed in too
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
        "who=the runner fold=1 incremental=0 tools=none held=none key=sk-made-up\n"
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
    assert!(!shown.contains("sk-made-up")); // the key is never logged
                                            // neither gives one (ant is not signed in): the session starts on the subscription, and one line says so
    let ran = h.run(&["session", "fix", &repo, &end, "x"]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        h.out("env"),
        "who=the runner fold=1 incremental=0 tools=none held=none key=none\n"
    );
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
    // the keychain gave none: the token is claude's ANTHROPIC_AUTH_TOKEN, and a key the caller had is not left beside it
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
        "who=the runner fold=1 incremental=0 tools=none held=none key=none\n"
    );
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
    assert!(!shown.contains("tok-made-up")); // the token is never logged
                                             // asked again for each session: the next one gets what ant gives then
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

#[test]
fn a_refusal_on_antigravity_rests_each_pool_tells_the_dev_chat_and_goes_on_as_claude() {
    let h = home("agy");
    let (repo, end) = (h.repo.display().to_string(), h.top.join("end.json"));
    fs::write(
        h.tools.join("state/sessions.json"),
        r#"{"":{"build":{"model":"opus","effort":"max"},"source":"antigravity"}}"#,
    )
    .unwrap();
    fs::write(h.tools.join("state/sources.json"), r#"{"plan":["subscription"],"build":["antigravity gemini-4-neon","antigravity gemini-4-argon","subscription"]}"#).unwrap();
    fs::write(h.tools.join("state/antigravity.on"), "x").unwrap();
    fs::write(h.tools.join("state/api-key.on"), "x").unwrap(); // the API credit is on too: agy gets its own key only
    fs::write(h.tools.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap(); // room is open: no real repo scan in the test
    let ran = h.run_with(
        &[
            "session",
            "build",
            &repo,
            &end.display().to_string(),
            "Do the task.",
        ],
        &[
            ("KEYCHAIN", "sk-made-up"),
            ("GEMINI_KEYCHAIN", "gem-made-up"),
        ],
    );
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    // Neon, then Argon, each with the Gemini key and no API key; then Claude Code takes the task at once, told a first session stopped
    let settings = r#"settings={"modelProvider":"gemini"}"#;
    assert_eq!(h.out("agy"), format!("gemini-4-neon high key=gem-made-up api=none {settings}\ngemini-4-argon high key=gem-made-up api=none {settings}\n"));
    assert!(h.out("agy-prompt").starts_with("A first session stopped partway: look at the folder's state, then go on.\n\n# Who does what") && h.out("agy-prompt").ends_with("\n\nAGY NOTE\n\n"), "{}", h.out("agy-prompt"));
    assert!(h.out("args").starts_with("-p\nA first session stopped partway: look at the folder's state, then go on.\n\n# Who does what\n\nFixing is ours.\n\nDo the task.\n\n") && !h.out("args").contains("--resume"), "{}", h.out("args"));
    let ended: Value = serde_json::from_str(&fs::read_to_string(&end).unwrap()).unwrap();
    assert_eq!(ended["result"], "READY - build");
    // each pool rests on its own until "Resets in 2h49m28s", said in queue.log; the dev chat is told once for each
    let now = jiff::Timestamp::now().as_second();
    let mut untils = vec![];
    for name in ["antigravity-gemini-until", "antigravity-argon-until"] {
        let until: i64 = fs::read_to_string(h.tools.join("state").join(name))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(
            (until - now - (2 * 3600 + 49 * 60 + 28)).abs() < 120,
            "{name}: {until}"
        );
        untils.push(until);
    }
    assert!(!h.tools.join("state/antigravity-misses").exists());
    let log = h.log();
    for said in [
        "  Antigravity's Gemini models refused: AGY_ERROR: {\"short_error\":\"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 2h49m28s.\"} \u{b7} back ",
        "  Antigravity's Gemini 4 Argon refused: AGY_ERROR: ",
        "  build session: Antigravity stopped partway: it goes on at once on Antigravity's Gemini 4 Argon\n",
        "  build session: Antigravity stopped partway: it goes on at once as a Claude Code session\n",
        "  build session: READY - build \u{b7} ",
    ] {
        assert!(log.contains(said), "{said}: {log}");
    }
    assert!(!log.contains("cut off"), "{log}");
    // each message went to the dev chat's own socket, between the messenger's two lines of dashes
    let told = h.out("tell");
    let sent: Vec<&str> = told
        .lines()
        .filter(|line| line.contains(" refused: back to it "))
        .collect();
    assert!(
        sent.len() == 2
            && sent[0].starts_with("Antigravity's Gemini models refused: back to it ")
            && sent[1].starts_with("Antigravity's Gemini 4 Argon refused: back to it "),
        "{told}"
    );
    assert_eq!(
        told.matches("SendMessage to \"uds:/t/dev.sock\" (the Claude session pr-watch-dev)")
            .count(),
        2,
        "{told}"
    );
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
            r#"{{"source":"claude","model":"opus","effort":"max","out_till":{}}}"#,
            untils[1]
        )),
        "{sources:?}"
    ); // the Claude run after a refusal: out till then

    // the key was read once for the session, from the service and account the keychain names, and is in agy's environment only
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
[ "$2" = "/usage" ] && exit 3
mkdir -p "$HOME/.gemini/antigravity-cli/log"
printf 'Print mode: conversation=c-1, sending message\nauthMethod=consumer\n' > "$HOME/.gemini/antigravity-cli/log/cli-1.log"
echo '{"event":"init","conversation_id":"c-1"}'
exit 3
"#;

#[test]
fn a_run_on_the_google_sign_in_turns_antigravity_off_and_says_so() {
    let h = home("agy-signedin");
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
    let said = "Antigravity ran on the Google sign-in";
    assert!(
        !h.tools.join("state/antigravity.on").exists(),
        "{}",
        h.log()
    );
    assert!(h.log().contains(said), "{}", h.log());
    assert!(h.out("tell").contains(said), "{}", h.out("tell"));
    assert!(!h.tools.join("state/antigravity-gemini-until").exists());
    assert!(!h.out("args").is_empty(), "Claude Code took the task");
}

#[test]
fn with_no_key_in_the_keychain_the_antigravity_step_is_dropped_and_one_line_says_so() {
    let h = home("agy-nokey");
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
    let ran = h.run(&["session", "build", &repo, &end, "Do the task."]);
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(h.out("agy"), "", "agy never started");
    assert!(!h.out("args").is_empty(), "Claude Code took the task");
    let line = "Antigravity is on but the keychain holds no prw-gemini-api-key, so it is skipped";
    assert_eq!(h.log().matches(line).count(), 1, "{}", h.log());
}

#[test]
fn a_session_that_names_company_data_never_starts_on_antigravity_nor_reads_the_key() {
    let h = home("agy-company");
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
    let ran = h.run_with(
        &[
            "session",
            "build",
            &repo,
            &end,
            "Fix KEY-1234 in acme-orders.",
        ],
        &[("GEMINI_KEYCHAIN", "gem-made-up")],
    );
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert_eq!(
        (h.out("agy"), h.out("security")),
        (String::new(), String::new())
    );
    assert!(
        h.out("args").contains("Fix KEY-1234 in acme-orders."),
        "{}",
        h.out("args")
    );
    let ran = h.run_with(
        &["session", "build", &repo, &end, "Rename a helper."],
        &[("GEMINI_KEYCHAIN", "gem-made-up")],
    );
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stderr),
        h.log()
    );
    assert!(h.out("agy").contains("gemini-4-neon"), "{}", h.out("agy"));
}

#[test]
fn what_a_session_left_running_in_its_folder_is_ended_and_said_once() {
    use prw_dev::ship::leftovers::{Leftovers, Proc};
    // every process in the folder or run from it, a live parent or not; never this process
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
    // the watchdog's net: no parent, under the work folder, not tmux
    let procs = [
        proc_of(5, 1, "/bin/zsh -c loop", "/w/work/testfix"),
        proc_of(6, 99, "zsh", "/w/work/testfix"),
        proc_of(7, 1, "tmux: server", "/w/work/x"),
        proc_of(8, 1, "zsh", "/w/dev"),
    ];
    assert_eq!(Leftovers(Vec::from(procs)).orphans("/w/work", 1), [5]);
    assert_eq!(
        [
            Leftovers::ended_line(3, "rust build session"),
            Leftovers::ended_line(0, "x")
        ],
        ["  ended 3 leftover processes of the rust build session", ""]
    );

    // for real: a child that leaves its own child behind, then exits; one in another folder with its parent alive stays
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
        .unwrap(); // a busy loop with a live parent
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
    assert_eq!(Leftovers::end(&h.repo, "rust build session", &h.tools), "");
    assert!(loops.wait().is_ok());
    assert!(stays.try_wait().unwrap().is_none());
    assert_eq!(Leftovers::end(&h.tools, "tools session", &h.tools), ""); // never the live tools folder, where the runners themselves run
    stays.kill().unwrap();
    let _ = stays.wait();
}

#[test]
fn an_empty_key_read_is_not_kept_the_next_look_asks_the_keychain_again() {
    let h = home("agy-reread");
    program(&h.top.join("bin/security"), "#!/bin/sh\nif [ -f \"$OUT/asked\" ]; then echo gem-made-up; else touch \"$OUT/asked\"; exit 44; fi\n");
    std::env::set_var(
        "PATH",
        format!("{}:/usr/bin:/bin", h.top.join("bin").display()),
    );
    std::env::set_var("OUT", &h.out);
    let mut world = SessionWorld::at(&h.tools, &h.repo, ErrorsWorld::flags());
    assert!(!world.agy_key(), "the first read gave none");
    assert!(
        world.agy_key(),
        "the next look asks again, and the key is there"
    );
}
