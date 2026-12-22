use super::*;

#[test]
fn a_day_is_expired_past_the_keep_days() {
    let now = clock::parse("2026-11-09").unwrap();
    assert!(!expired("2026-11-02", now, 7), "7 days old is kept");
    assert!(expired("2026-11-01", now, 7), "8 days old goes");
    assert!(!expired("not a day", now, 7));
}

#[test]
fn only_the_app_s_own_events_are_logged() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-own-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    let subscriber = tracing_subscriber::registry().with(Logs::new(&state).layer());
    tracing::subscriber::with_default(subscriber, || {
        tracing::debug!(target: "hyper_util::client::legacy::pool", "take?");
        tracing::info!(target: "prw_review::press", "a");
        action("b");
        event("c");
        tracing::info!(target: "state-machine", "d");
    });
    let read = |name: &str| std::fs::read_to_string(state.log(name)).unwrap_or_default();
    let lines: Vec<String> = read(ACTIONS)
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_string())
        .collect();
    assert_eq!(lines, ["a", "b"]);
    assert!(read(EVENTS).trim_end().ends_with(" c"));
    assert!(read(STATE_MACHINE).trim_end().ends_with(" d"));
}

fn state_with_spans(name: &str, text: &str) -> StateDir {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-{name}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.archive()).unwrap();
    std::fs::write(state.log(SPANS), text).unwrap();
    state
}

#[test]
fn rotate_reads_the_spans_day_just_before_the_move() {
    let state = state_with_spans(
        "spans-day",
        "2026-12-07T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n\
         2026-12-07T10:00:05Z {\"ms\":60.0,\"span\":\"github.call\"}\n",
    );
    std::fs::write(
        state.archive().join("spans-2026-12-06.log.gz"),
        "2026-12-06T10:00:00Z {\"ms\":1.0,\"span\":\"github.call\"}\n",
    )
    .unwrap();
    let now = clock::parse("2026-12-09").unwrap();
    let rotated = Logs::new(&state).rotate(7, now).unwrap();
    let day = rotated.spans.expect("the day's spans were read");
    assert_eq!(day.day.as_deref(), Some("2026-12-07"));
    assert_eq!(day.spans.len(), 1);
    assert_eq!(day.spans[0].count, 2, "the archive's lines do not count");
    assert!(!state.log(SPANS).exists());
    assert!(state.archive().join("spans-2026-12-07.log.gz").exists());
}

#[test]
fn a_spans_file_of_today_is_not_read_or_moved() {
    let state = state_with_spans(
        "spans-today",
        "2026-12-09T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n",
    );
    let now = clock::parse("2026-12-09").unwrap() + 3600;
    let rotated = Logs::new(&state).rotate(7, now).unwrap();
    assert!(rotated.spans.is_none());
    assert!(state.log(SPANS).exists());
}

#[test]
fn the_8th_day_s_spans_archive_goes() {
    let state = state_with_spans("spans-old", "");
    for day in ["2026-12-01", "2026-12-02"] {
        std::fs::write(state.archive().join(format!("spans-{day}.log.gz")), "x").unwrap();
    }
    let now = clock::parse("2026-12-09").unwrap();
    let rotated = Logs::new(&state).rotate(7, now).unwrap();
    assert_eq!(rotated.deleted, 1);
    assert!(!state.archive().join("spans-2026-12-01.log.gz").exists());
    assert!(state.archive().join("spans-2026-12-02.log.gz").exists());
}

fn rotated_at_noon_of_the_9th(test: &str, text: &[u8], changed: &str) -> (StateDir, Rotated) {
    let state = StateDir::new(prw_types::fresh_dir(&format!("prw-log-{test}")));
    std::fs::create_dir_all(state.logs()).unwrap();
    let path = state.log(DASHBOARD);
    std::fs::write(&path, text).unwrap();
    let changed = u64::try_from(clock::parse(changed).unwrap()).unwrap();
    let file = OpenOptions::new().append(true).open(&path).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(changed))
        .unwrap();
    let noon = clock::parse("2026-12-09T12:00:00Z").unwrap();
    let rotated = Logs::new(&state).rotate(7, noon).unwrap();
    (state, rotated)
}

fn assert_put_away_under(day: &str, state: &StateDir, rotated: &Rotated) {
    assert_eq!(rotated.archived, 1);
    assert!(!state.log(DASHBOARD).exists());
    let archive = state.archive().join(format!("{DASHBOARD}-{day}.log.gz"));
    assert!(archive.exists(), "{}", archive.display());
}

fn assert_stays(state: &StateDir, rotated: &Rotated) {
    assert_eq!(rotated.archived, 0);
    assert!(state.log(DASHBOARD).exists());
}

#[test]
fn a_log_goes_by_its_first_dated_line_when_older_lines_have_no_date() {
    let (state, rotated) = rotated_at_noon_of_the_9th(
        "undated-then-yesterday",
        b"Quit: app stopped\n2026-12-08T10:00:00Z x\n2026-12-09T10:00:00Z y\n",
        "2026-12-09T10:00:00Z",
    );
    assert_put_away_under("2026-12-08", &state, &rotated);
}

#[test]
fn a_log_whose_first_dated_line_is_of_today_stays() {
    let (state, rotated) = rotated_at_noon_of_the_9th(
        "undated-then-today",
        b"Quit: app stopped\n2026-12-09T10:00:00Z x\n",
        "2026-12-08T10:00:00Z",
    );
    assert_stays(&state, &rotated);
}

#[test]
fn a_log_with_no_date_goes_by_the_day_of_its_last_change() {
    let text = b"Quit: app stopped\nrelaunch failed\n";
    let (state, rotated) =
        rotated_at_noon_of_the_9th("undated-yesterday", text, "2026-12-08T10:00:00Z");
    assert_put_away_under("2026-12-08", &state, &rotated);
    let (state, rotated) =
        rotated_at_noon_of_the_9th("undated-today", text, "2026-12-09T10:00:00Z");
    assert_stays(&state, &rotated);
}

#[test]
fn a_log_with_bytes_that_are_no_utf8_is_put_away() {
    let (state, rotated) = rotated_at_noon_of_the_9th(
        "no-utf8",
        b"Quit: \xff\xfe\n2026-12-08T10:00:00Z x\n",
        "2026-12-09T10:00:00Z",
    );
    assert_put_away_under("2026-12-08", &state, &rotated);
}

#[test]
fn an_empty_log_has_nothing_to_put_away() {
    let (state, rotated) = rotated_at_noon_of_the_9th("empty", b"", "2026-12-08T10:00:00Z");
    assert_stays(&state, &rotated);
}

#[test]
fn a_spans_line_that_is_no_utf8_does_not_hide_the_day_s_other_spans() {
    let state = state_with_spans("spans-no-utf8", "");
    std::fs::write(
        state.log(SPANS),
        b"\xff\n2026-12-07T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n",
    )
    .unwrap();
    let now = clock::parse("2026-12-09").unwrap();
    let day = Logs::new(&state).rotate(7, now).unwrap().spans;
    let day = day.expect("the day's spans were read");
    assert_eq!(day.day.as_deref(), Some("2026-12-07"));
    assert_eq!(day.spans.len(), 1);
    assert_eq!(day.spans[0].count, 1);
}

#[test]
fn log_lines_redact_secrets_and_keep_plain_lines_under_limit() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-redact-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    let atlassian = "ATATT3xFfGF0aBcDeFgHiJkLmNoPqR==";
    let url_tok = "tok987654321";
    let anthropic = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz";
    let google = "AIzaSyAbCdEfGhIjKlMnOpQrStUvWxYz0123456";
    let long_plain = "a".repeat(1200);

    let subscriber = tracing_subscriber::registry().with(Logs::new(&state).layer());
    tracing::subscriber::with_default(subscriber, || {
        action(&format!("jira {atlassian} failed"));
        Logs::new(&state).line(
            ACTIONS,
            &format!("clone https://{url_tok}@host.example/org/repo.git"),
        );
        event(&format!("orders #1: key {anthropic}"));
        action(&format!("app: panicked at src/main.rs:1: key={google}"));
        action("plain line stays");
        Logs::new(&state).line(ACTIONS, &long_plain);
    });

    let actions = std::fs::read_to_string(state.log(ACTIONS)).unwrap();
    let events = std::fs::read_to_string(state.log(EVENTS)).unwrap();
    for secret in [atlassian, url_tok, google] {
        assert!(
            !actions.contains(secret),
            "actions leaked {secret}: {actions}"
        );
    }
    assert!(
        !events.contains(anthropic),
        "events leaked {anthropic}: {events}"
    );
    assert!(actions.contains("<secret>"), "{actions}");
    assert!(events.contains("<secret>"), "{events}");
    assert!(
        actions
            .lines()
            .any(|line| line.ends_with(" plain line stays")),
        "{actions}"
    );
    let last_payload = actions.lines().last().unwrap().split_once(' ').unwrap().1;
    assert_eq!(last_payload.chars().count(), LONGEST);
}

#[test]
fn a_line_into_a_folder_that_is_there_makes_no_folder() {
    let dir = prw_types::fresh_dir("prw-log-folder-there");
    let path = dir.join("actions.log");
    reset_folder_makes();
    for n in 0..100 {
        append(&path, &format!("line {n}\n"));
    }
    assert_eq!(folder_makes(), 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 100);
}

#[test]
fn the_first_line_makes_a_missing_folder_once() {
    let dir = prw_types::fresh_dir("prw-log-folder-missing");
    let path = dir.join("state").join("logs").join("actions.log");
    reset_folder_makes();
    append(&path, "line 0\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "line 0\n");
    assert_eq!(folder_makes(), 1);
    for n in 1..100 {
        append(&path, &format!("line {n}\n"));
    }
    assert_eq!(folder_makes(), 1);
    let want: Vec<String> = (0..100).map(|n| format!("line {n}")).collect();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().collect::<Vec<_>>(), want);
}

#[test]
fn a_folder_gone_between_two_lines_is_made_again() {
    let dir = prw_types::fresh_dir("prw-log-folder-gone");
    let folder = dir.join("logs");
    let path = folder.join("actions.log");
    append(&path, "first\n");
    std::fs::remove_dir_all(&folder).unwrap();
    append(&path, "second\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "second\n");
}
