use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_types::failure::Failure;

use super::*;
use crate::lane::LaneJob;

const BOUND: Duration = Duration::from_secs(5);

struct Rows;

impl Rows {
    fn put(name: String) -> LaneJob<impl FnOnce(&mut Db) -> Result<(), Failure> + Send + 'static> {
        LaneJob(move |db: &mut Db| {
            db.write::<(), Failure>(|tx| {
                tx.exec("INSERT INTO serve (name, value) VALUES (?1, 'v')", [&name])?;
                Ok(())
            })
        })
    }

    fn found(db: &Db, name: &str) -> Option<String> {
        db.rx()
            .query_opt("SELECT value FROM serve WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn count(db: &Db, prefix: &str) -> i64 {
        db.rx()
            .query_row(
                "SELECT count(*) FROM serve WHERE name LIKE ?1",
                [format!("{prefix}%")],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn names(db: &Db, prefix: &str) -> Vec<String> {
        db.rx()
            .query_map(
                "SELECT name FROM serve WHERE name LIKE ?1 ORDER BY rowid",
                [format!("{prefix}%")],
                |row| row.get(0),
            )
            .unwrap()
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("prw-writer-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn db(&self) -> PathBuf {
        self.0.join("pr-watch.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn memory_writer() -> DbWriter {
    DbWriter::from_db(prw_store::store::open(Path::new(":memory:")).unwrap()).unwrap()
}

#[test]
fn a_write_that_panics_leaves_the_writer_running() {
    let db = prw_store::store::open(Path::new(":memory:")).unwrap();
    let writer = DbWriter::from_db(db).unwrap();

    let panicked = writer.write_blocking(LaneJob(|_: &mut Db| -> i64 { panic!("bad write") }));
    let after = writer.write_blocking(LaneJob(|_: &mut Db| 7));

    assert!(matches!(panicked, Err(Write::Dropped)));
    assert!(matches!(after, Ok(7)));
}

#[test]
fn a_panic_inside_an_open_transaction_leaves_no_row_and_an_idle_connection() {
    let writer = memory_writer();

    let panicked = writer.write_blocking(LaneJob(|db: &mut Db| {
        let _ = db.write::<(), Failure>(|tx| {
            tx.exec("INSERT INTO serve (name, value) VALUES ('half', 'v')", [])?;
            panic!("bad write")
        });
    }));
    let (idle, left) = writer
        .write_blocking(LaneJob(|db: &mut Db| {
            (db.is_idle(), Rows::found(db, "half"))
        }))
        .unwrap();

    assert!(matches!(panicked, Err(Write::Dropped)));
    assert!(idle, "the connection still holds the panicked transaction");
    assert_eq!(left, None);
}

#[test]
fn a_panic_inside_a_write_step_leaves_no_row_and_an_idle_connection() {
    let writer = memory_writer();

    let panicked = writer.write_blocking(LaneJob(|db: &mut Db| {
        let _: Result<(), Failure> = Db::write_step_in(
            db,
            |db| db,
            |db| {
                db.write::<(), Failure>(|tx| {
                    tx.exec("INSERT INTO serve (name, value) VALUES ('step', 'v')", [])?;
                    Ok(())
                })?;
                panic!("bad step")
            },
        );
    }));
    let (idle, left) = writer
        .write_blocking(LaneJob(|db: &mut Db| {
            (db.is_idle(), Rows::found(db, "step"))
        }))
        .unwrap();

    assert!(matches!(panicked, Err(Write::Dropped)));
    assert!(idle, "the connection still holds the panicked step");
    assert_eq!(left, None);
}

#[test]
fn writes_from_one_thread_are_applied_in_the_order_they_were_sent() {
    let writer = memory_writer();
    let sent: Vec<String> = (0..200).map(|n| format!("order-{n:03}")).collect();

    let answers: Vec<_> = sent
        .iter()
        .map(|name| writer.write_blocking(Rows::put(name.clone())))
        .collect();
    let applied = writer
        .write_blocking(LaneJob(|db: &mut Db| Rows::names(db, "order-")))
        .unwrap();

    assert!(answers.iter().all(|answer| matches!(answer, Ok(Ok(())))));
    assert_eq!(applied, sent);
}

#[test]
fn more_writes_than_the_queue_holds_wait_their_turn_and_all_apply() {
    let writer = memory_writer();
    let slow = writer.handle().unwrap();
    let (began, begun) = std_mpsc::sync_channel(1);
    let sleeper = std::thread::spawn(move || {
        slow.write_blocking(LaneJob(move |_: &mut Db| {
            began.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }))
    });
    begun.recv().unwrap();

    let senders: Vec<_> = (0..4)
        .map(|part| {
            let handle = writer.handle().unwrap();
            std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap();
                let local = tokio::task::LocalSet::new();
                local.block_on(&runtime, async move {
                    let mut writes = tokio::task::JoinSet::new();
                    for n in 0..3 * CAPACITY / 4 {
                        let handle = handle.clone();
                        let put = Rows::put(format!("many-{part}-{n:03}"));
                        writes.spawn_local(async move { handle.write(put).await });
                    }
                    writes.join_all().await
                })
            })
        })
        .collect();
    let answers: Vec<_> = senders
        .into_iter()
        .flat_map(|sender| sender.join().unwrap())
        .collect();
    let slept = sleeper.join().unwrap();
    let applied = writer
        .write_blocking(LaneJob(|db: &mut Db| Rows::count(db, "many-")))
        .unwrap();

    assert!(matches!(slept, Ok(())));
    assert_eq!(answers.len(), 3 * CAPACITY);
    assert!(answers.iter().all(|answer| matches!(answer, Ok(Ok(())))));
    assert_eq!(applied, i64::try_from(3 * CAPACITY).unwrap());
}

#[test]
fn dropping_the_writer_applies_every_queued_write_first() {
    let folder = Folder::new("drop");
    let writer = DbWriter::from_db(prw_store::store::open(&folder.db()).unwrap()).unwrap();
    let handle = writer.handle().unwrap();
    let (held, holding) = std_mpsc::sync_channel(1);
    let (go, gate) = std_mpsc::sync_channel::<()>(1);
    let (job, _) = WriteHandle::boxed(LaneJob(move |_: &mut Db| {
        held.send(()).unwrap();
        let _ = gate.recv();
    }));
    handle.sender.blocking_send(job).unwrap();
    holding.recv().unwrap();
    let queued: Vec<String> = (0..20).map(|n| format!("queued-{n:02}")).collect();
    for name in &queued {
        let (job, _) = WriteHandle::boxed(Rows::put(name.clone()));
        handle.sender.blocking_send(job).unwrap();
    }
    let watch = handle.sender.downgrade();
    drop(handle);
    let release = std::thread::spawn(move || {
        while watch.strong_count() > 0 {
            std::thread::yield_now();
        }
        go.send(()).unwrap();
    });

    drop(writer);
    let reopened = prw_store::store::open(&folder.db()).unwrap();
    let (count, applied) = (
        Rows::count(&reopened, "queued-"),
        Rows::names(&reopened, "queued-"),
    );
    release.join().unwrap();

    assert_eq!(count, 20);
    assert_eq!(applied, queued);
}

#[test]
fn a_handle_that_outlives_the_writer_never_hangs_its_next_write() {
    let writer = memory_writer();
    let handle = writer.handle().unwrap();
    let watch = handle.sender.downgrade();
    let (done, answered) = std_mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let stopper = std::thread::spawn(move || drop(writer));
        while watch.strong_count() > 1 {
            std::thread::yield_now();
        }
        let answer = handle.write_blocking(LaneJob(|_: &mut Db| 7));
        drop(handle);
        stopper.join().unwrap();
        done.send(answer).unwrap();
    });

    let answer = answered
        .recv_timeout(BOUND)
        .expect("the late write or the writer's stop hung");

    assert!(
        matches!(answer, Ok(7) | Err(Write::Stopped)),
        "the late write answered {answer:?}"
    );
}

#[test]
fn a_database_that_cannot_be_opened_fails_the_start_and_leaves_no_thread() {
    let folder = Folder::new("start");
    let file = folder.0.join("state");
    fs::write(&file, "a file where the state folder goes").unwrap();
    let state_dir = StateDir::new(&file);
    let (done, answered) = std_mpsc::sync_channel(1);
    std::thread::spawn(move || done.send(DbWriter::start(&state_dir).is_err()).unwrap());

    let failed = answered
        .recv_timeout(BOUND)
        .expect("the start never came back");

    assert!(failed);
}
