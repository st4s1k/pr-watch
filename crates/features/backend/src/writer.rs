use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc as std_mpsc;
use std::thread::JoinHandle;

use prw_core::log;
use prw_store::store::{Db, Store};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use tokio::sync::{mpsc, oneshot};

use crate::error::Write;

const CAPACITY: usize = 64;

type Job = Box<dyn FnOnce(&mut Db) + Send + 'static>;

#[derive(Clone)]
pub struct WriteHandle {
    sender: mpsc::Sender<Job>,
}

impl WriteHandle {
    pub async fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        let (reply_tx, reply_rx) = oneshot::channel();
        let boxed: Job = Box::new(move |db| {
            let _ = reply_tx.send(job(db));
        });
        self.sender.send(boxed).await.map_err(|_| Write::Stopped)?;
        reply_rx.await.map_err(|_| Write::Dropped)
    }

    pub fn write_blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        let (reply_tx, reply_rx) = oneshot::channel();
        let boxed: Job = Box::new(move |db| {
            let _ = reply_tx.send(job(db));
        });
        self.sender
            .blocking_send(boxed)
            .map_err(|_| Write::Stopped)?;
        reply_rx.blocking_recv().map_err(|_| Write::Dropped)
    }
}

pub struct DbWriter {
    sender: Option<mpsc::Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl DbWriter {
    pub fn start(state_dir: &StateDir) -> Result<DbWriter, Failure> {
        let dir = state_dir.clone();
        let (ready_tx, ready_rx) = std_mpsc::sync_channel::<Result<(), Failure>>(1);
        let (sender, receiver) = mpsc::channel(CAPACITY);
        let thread = std::thread::Builder::new()
            .name("prw-db-writer".into())
            .spawn(move || {
                let mut db = match Store::open_app(&dir) {
                    Ok(db) => db,
                    Err(why) => {
                        let _ = ready_tx.send(Err(usage(why.to_string())));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));
                Self::drive(&mut db, receiver);
            })
            .map_err(|why| usage(format!("db writer thread failed: {why}")))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(DbWriter {
                sender: Some(sender),
                thread: Some(thread),
            }),
            Ok(Err(why)) => {
                drop(sender);
                let _ = thread.join();
                Err(why)
            }
            Err(_) => {
                drop(sender);
                let _ = thread.join();
                Err(usage("db writer thread stopped before ready"))
            }
        }
    }

    pub fn from_db(mut db: Db) -> Result<DbWriter, Failure> {
        let (sender, receiver) = mpsc::channel(CAPACITY);
        let thread = std::thread::Builder::new()
            .name("prw-db-writer".into())
            .spawn(move || Self::drive(&mut db, receiver))
            .map_err(|why| usage(format!("db writer thread failed: {why}")))?;
        Ok(DbWriter {
            sender: Some(sender),
            thread: Some(thread),
        })
    }

    pub fn handle(&self) -> Result<WriteHandle, Write> {
        self.sender
            .clone()
            .map(|sender| WriteHandle { sender })
            .ok_or(Write::Closed)
    }

    fn drive(db: &mut Db, mut receiver: mpsc::Receiver<Job>) {
        while let Some(job) = receiver.blocking_recv() {
            if catch_unwind(AssertUnwindSafe(|| job(db))).is_err() {
                log::action("db writer: a write panicked; the writer goes on");
            }
        }
    }

    pub async fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        self.handle()?.write(job).await
    }

    pub fn write_blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Write> {
        self.handle()?.write_blocking(job)
    }
}

impl Drop for DbWriter {
    fn drop(&mut self) {
        drop(self.sender.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "tests/writer.rs"]
mod tests;
