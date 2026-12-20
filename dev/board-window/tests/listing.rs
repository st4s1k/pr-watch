use crate::common::{source, Case, Tools};
use jiff::tz::TimeZone;
use prw_dev::cmds::devhome::DevHome;
use prw_dev::reader::series::{self, AgyWindow};
use prw_dev::reader::sources::Pool;
use prw_dev::reader::{shares, Kept, Moment};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn crowded(name: &str) -> Case {
    let case = Case::new(name);
    let sessions = DevHome::of(case.path()).join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    for i in 0..500 {
        fs::write(sessions.join(format!("2026-09-01-{i:04}-old.note")), "").unwrap();
    }
    case
}

fn read_of(case: &Case, kept: &mut Kept) -> Value {
    let mut read = json!({});
    Moment::made_up(case.path(), &source(&case.name)).overlay(kept, &mut read);
    read
}

fn listings_of(kept: &Kept, dir: &Path) -> usize {
    kept.listed.lists.get(dir).copied().unwrap_or(0)
}

#[test]
fn one_full_read_lists_the_sessions_folder_once() {
    let case = crowded("day");
    let sessions = DevHome::of(case.path()).join("sessions");
    let mut shared = Kept::default();
    read_of(&case, &mut shared);
    assert_eq!(listings_of(&shared, &sessions), 1);
    let mut apart = Kept::default();
    apart.listed.apart = true;
    read_of(&case, &mut apart);
    assert!(
        listings_of(&apart, &sessions) > 3,
        "each part listing for itself: {}",
        listings_of(&apart, &sessions)
    );
}

#[test]
fn the_shared_listing_changes_no_card() {
    for name in ["day", "lanes", "parked", "room"] {
        let case = crowded(name);
        let mut apart = Kept::default();
        apart.listed.apart = true;
        let before = read_of(&case, &mut apart);
        let after = read_of(&case, &mut Kept::default());
        assert_eq!(
            serde_json::to_string(&before).unwrap(),
            serde_json::to_string(&after).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn a_second_read_with_kept_results_reads_as_a_fresh_one() {
    for name in ["day", "lanes", "parked", "room"] {
        let case = crowded(name);
        let mut kept = Kept::default();
        read_of(&case, &mut kept);
        let again = read_of(&case, &mut kept);
        let fresh = read_of(&case, &mut Kept::default());
        assert_eq!(
            serde_json::to_string(&again).unwrap(),
            serde_json::to_string(&fresh).unwrap(),
            "{name}"
        );
    }
}

fn pass<T>(kept: &mut Kept, read: impl FnOnce(&mut Kept) -> T) -> T {
    kept.listed.begin();
    let got = read(kept);
    kept.listed.end();
    got
}

struct Week {
    tools: Tools,
    start: i64,
    end: i64,
    tz: TimeZone,
}

impl Week {
    fn new(name: &str) -> Week {
        let tools = Tools::new(name);
        let now = jiff::Timestamp::now().as_second();
        let tz = TimeZone::system();
        let stamp = jiff::Timestamp::from_second(now - 600)
            .unwrap()
            .to_zoned(tz.clone())
            .strftime("%Y%m%d-%H%M%S")
            .to_string();
        for (n, sid) in ["sid-tools", "sid-groom", "sid-other"].iter().enumerate() {
            let label = ["build", "groom", "doctor"][n];
            tools.file(
                &format!("sessions/{stamp}-{label}.txt.sid"),
                &format!("{sid}\n"),
            );
            tools.file(
                &format!("sessions/{stamp}-{label}.txt.how"),
                &format!("{label} · gemini-4-neon high\ntools\n"),
            );
            let dir = tools
                .path()
                .parent()
                .unwrap()
                .join("brain")
                .join(sid)
                .join(".system_generated/logs");
            fs::create_dir_all(&dir).unwrap();
            let at = jiff::Timestamp::from_second(now - 300).unwrap().to_string();
            let line = json!({
                "step_index": 1,
                "created_at": at,
                "type": "PLANNER_RESPONSE",
                "model": "gemini-2.5-pro",
                "input_tokens": 1_000_000,
                "output_tokens": 1_000_000,
                "content": "ok"
            });
            fs::write(dir.join("transcript_full.jsonl"), format!("{line}\n")).unwrap();
        }
        Week {
            tools,
            start: now - 3600,
            end: now + 3600,
            tz,
        }
    }

    fn brain(&self) -> std::path::PathBuf {
        self.tools.path().parent().unwrap().join("brain")
    }

    fn callers(&self, kept: &mut Kept) -> usize {
        let db = self.tools.path().join("none.db");
        pass(kept, |k| {
            series::agy_callers(k, self.tools.path(), &db, self.start, &self.tz)
                .builds
                .len()
        })
    }
}

#[test]
fn a_second_read_with_no_file_changed_opens_no_session_id_file() {
    let w = Week::new("sid-opens");
    let mut kept = Kept::default();
    assert_eq!(w.callers(&mut kept), 3);
    let opened = kept.reads;
    assert!(opened >= 3, "the first read opens each file: {opened}");
    assert_eq!(w.callers(&mut kept), 3);
    assert_eq!(
        kept.reads, opened,
        "an unchanged file costs a stat, not an open"
    );
    let sessions = w.tools.path().join("sessions");
    let one = fs::read_dir(&sessions)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().ends_with("-groom.txt.sid"))
        .unwrap();
    fs::write(one.path(), "sid-groom\nsid-more\n").unwrap();
    assert_eq!(w.callers(&mut kept), 4);
    assert_eq!(kept.reads, opened + 1, "one changed file is one open");
}

fn old_folder(brain: &Path, sid: &str, at: std::time::SystemTime) {
    let dir = brain.join(sid).join(".system_generated/logs");
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("transcript_full.jsonl");
    fs::write(&log, "{}\n").unwrap();
    fs::File::options()
        .write(true)
        .open(&log)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

#[test]
fn a_second_read_stats_only_the_brain_logs_inside_the_window() {
    let w = Week::new("brain-kept");
    let brain = w.brain();
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    for i in 0..40 {
        old_folder(&brain, &format!("sid-old-{i}"), old);
    }
    let db = w.tools.path().join("none.db");
    let window = AgyWindow {
        pool: Pool::Gemini,
        start: w.start,
        end: w.end,
    };
    let read = |kept: &mut Kept| {
        pass(kept, |k| {
            series::read_agy_rows(k, w.tools.path(), &brain, &db, window, &w.tz).len()
        })
    };
    let mut kept = Kept::default();
    assert_eq!(read(&mut kept), 3);
    assert_eq!(kept.listed.stats, 43, "the first read stats each log once");
    assert_eq!(listings_of(&kept, &brain), 1);
    assert_eq!(read(&mut kept), 3);
    assert_eq!(kept.listed.stats, 43, "unchanged brain dir reuses the scan");
    assert_eq!(listings_of(&kept, &brain), 1);
    old_folder(&brain, "sid-new", old);
    assert_eq!(read(&mut kept), 3);
    assert_eq!(kept.listed.stats, 47, "a new folder rescans recent logs");
    assert_eq!(listings_of(&kept, &brain), 2);
    fs::remove_dir_all(brain.join("sid-other")).unwrap();
    assert_eq!(read(&mut kept), 2, "a gone folder counts no more");
    assert_eq!(kept.listed.stats, 49);
    assert_eq!(listings_of(&kept, &brain), 3);
}

#[test]
fn brain_scan_expires_after_thirty_seconds() {
    use std::time::{Duration, Instant};

    let w = Week::new("brain-ttl");
    let brain = w.brain();
    let old = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000);
    for i in 0..5 {
        old_folder(&brain, &format!("sid-old-{i}"), old);
    }
    let mut kept = Kept::default();
    let t0 = Instant::now();
    assert_eq!(kept.listed.brain_at(&brain, w.start, t0).len(), 8);
    assert_eq!(listings_of(&kept, &brain), 1);
    assert_eq!(kept.listed.stats, 8);

    let t1 = t0 + Duration::from_secs(29);
    assert_eq!(kept.listed.brain_at(&brain, w.start, t1).len(), 8);
    assert_eq!(listings_of(&kept, &brain), 1, "reused within 30 s");
    assert_eq!(kept.listed.stats, 8);

    let t2 = t0 + Duration::from_secs(30);
    assert_eq!(kept.listed.brain_at(&brain, w.start, t2).len(), 8);
    assert_eq!(listings_of(&kept, &brain), 2, "rescanned at 30 s");
    assert_eq!(kept.listed.stats, 11, "only recent logs are restatted");

    let t3 = t2 + Duration::from_secs(29);
    assert_eq!(kept.listed.brain_at(&brain, w.start, t3).len(), 8);
    assert_eq!(listings_of(&kept, &brain), 2, "reused again after rescan");
    assert_eq!(kept.listed.stats, 11);
}

#[test]
fn agy_usage_cache_is_parsed_once_until_it_changes() {
    let w = Week::new("agy-cache-kept");
    let brain = w.brain();
    let db = w.tools.path().join("none.db");
    let window = AgyWindow {
        pool: Pool::Gemini,
        start: w.start,
        end: w.end,
    };
    let mut kept = Kept::default();
    let rows = pass(&mut kept, |k| {
        let rows = series::read_agy_rows(k, w.tools.path(), &brain, &db, window, &w.tz);
        let _ = shares::read_agy(
            k,
            w.tools.path(),
            &brain,
            Pool::Gemini,
            w.start,
            w.end,
            &w.tz,
        );
        rows
    });
    assert_eq!(rows.len(), 3);
    let parsed_after_write = kept.parsed;
    let rows = pass(&mut kept, |k| {
        let rows = series::read_agy_rows(k, w.tools.path(), &brain, &db, window, &w.tz);
        let _ = shares::read_agy(
            k,
            w.tools.path(),
            &brain,
            Pool::Gemini,
            w.start,
            w.end,
            &w.tz,
        );
        rows
    });
    assert_eq!(rows.len(), 3);
    assert_eq!(
        kept.parsed, parsed_after_write,
        "cached agy usage is not reparsed when unchanged"
    );

    let mut fresh = Kept::default();
    let rows = pass(&mut fresh, |k| {
        let rows = series::read_agy_rows(k, w.tools.path(), &brain, &db, window, &w.tz);
        let _ = shares::read_agy(
            k,
            w.tools.path(),
            &brain,
            Pool::Gemini,
            w.start,
            w.end,
            &w.tz,
        );
        rows
    });
    assert_eq!(rows.len(), 3);
    assert_eq!(
        fresh.parsed, 1,
        "a fresh Kept parses agy-usage-cache.json once across series and shares"
    );
    let _ = pass(&mut fresh, |k| {
        series::read_agy_rows(k, w.tools.path(), &brain, &db, window, &w.tz)
    });
    assert_eq!(fresh.parsed, 1, "a second read does not reparse");

    let cache_file = DevHome::of(w.tools.path()).join("usage/agy-usage-cache.json");
    let mut text = fs::read_to_string(&cache_file).unwrap();
    text.push('\n');
    fs::write(&cache_file, text).unwrap();
    let _ = pass(&mut fresh, |k| {
        series::read_agy_rows(k, w.tools.path(), &brain, &db, window, &w.tz)
    });
    assert_eq!(fresh.parsed, 2, "a changed file mark reparses once");
}

#[test]
fn prw_db_callers_are_cached_by_file_mark() {
    let w = Week::new("prw-db-kept");
    let db_path = w.tools.path().join("pr-watch.db");
    {
        let db = prw_store::store::open(&db_path).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                ("s1", "review", "k1", "org/repo#1", "j1", "github.com", "sid-prw-1", w.start, "done"),
            )?;
            Ok::<_, anyhow::Error>(())
        })
        .unwrap();
    }
    let mut kept = Kept::default();
    let first = pass(&mut kept, |k| {
        series::agy_callers(k, w.tools.path(), &db_path, w.start, &w.tz)
    });
    assert!(first.prwatch.contains("sid-prw-1"));
    let reads_after_first = kept.reads;
    let second = pass(&mut kept, |k| {
        series::agy_callers(k, w.tools.path(), &db_path, w.start, &w.tz)
    });
    assert!(second.prwatch.contains("sid-prw-1"));
    assert_eq!(
        kept.reads, reads_after_first,
        "unchanged pr-watch.db is not requeried"
    );

    {
        let db = prw_store::store::open(&db_path).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                ("s2", "review", "k2", "org/repo#2", "j2", "github.com", "sid-prw-2", w.start, "done"),
            )?;
            Ok::<_, anyhow::Error>(())
        })
        .unwrap();
    }
    let third = pass(&mut kept, |k| {
        series::agy_callers(k, w.tools.path(), &db_path, w.start, &w.tz)
    });
    assert!(third.prwatch.contains("sid-prw-1"));
    assert!(third.prwatch.contains("sid-prw-2"));
    assert_eq!(
        kept.reads,
        reads_after_first + 1,
        "updated pr-watch.db is requeried once"
    );
}

#[test]
fn the_brain_folders_are_stat_once_per_read_for_the_rows_and_the_shares() {
    let w = Week::new("brain-stats");
    let db = w.tools.path().join("none.db");
    let mut kept = Kept::default();
    pass(&mut kept, |k| {
        let window = AgyWindow {
            pool: Pool::Gemini,
            start: w.start,
            end: w.end,
        };
        let rows = series::read_agy_rows(k, w.tools.path(), &w.brain(), &db, window, &w.tz);
        assert_eq!(rows.len(), 3);
        for pool in [Pool::Gemini, Pool::Claude] {
            let _ = shares::read_agy(k, w.tools.path(), &w.brain(), pool, w.start, w.end, &w.tz);
        }
    });
    assert_eq!(kept.listed.stats, 3, "3 brain folders, each stat once");
}
