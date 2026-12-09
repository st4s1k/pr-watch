use std::sync::mpsc as std_mpsc;
use std::thread::JoinHandle;

use prw_store::store::{Db, Store};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use tokio::sync::{mpsc, oneshot};

const CAPACITY: usize = 64;

type Job = Box<dyn FnOnce(&mut Db) + Send + 'static>;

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

    fn drive(db: &mut Db, mut receiver: mpsc::Receiver<Job>) {
        while let Some(job) = receiver.blocking_recv() {
            job(db);
        }
    }

    pub async fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, String> {
        let sender = self
            .sender
            .as_ref()
            .ok_or_else(|| "db writer is closed".to_string())?;
        let (reply_tx, reply_rx) = oneshot::channel();
        let boxed: Job = Box::new(move |db| {
            let _ = reply_tx.send(job(db));
        });
        sender
            .send(boxed)
            .await
            .map_err(|_| "db writer stopped".to_string())?;
        reply_rx
            .await
            .map_err(|_| "db writer dropped before answering".to_string())
    }

    pub fn write_blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, String> {
        let sender = self
            .sender
            .as_ref()
            .ok_or_else(|| "db writer is closed".to_string())?;
        let (reply_tx, reply_rx) = oneshot::channel();
        let boxed: Job = Box::new(move |db| {
            let _ = reply_tx.send(job(db));
        });
        sender
            .blocking_send(boxed)
            .map_err(|_| "db writer stopped".to_string())?;
        reply_rx
            .blocking_recv()
            .map_err(|_| "db writer dropped before answering".to_string())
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
