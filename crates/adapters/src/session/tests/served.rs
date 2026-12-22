#![allow(clippy::disallowed_methods)]
use crate::session::endpoint::Listener;
use prw_types::statedir::StateDir;
use std::future::Future;
use std::sync::mpsc;

pub fn state(tag: &str) -> StateDir {
    let dir = prw_types::fresh_dir(&format!("prw-c{tag}"));
    std::fs::create_dir_all(dir.join("sessions")).expect("the sessions folder");
    StateDir::new(dir)
}

pub fn served<F, Fut>(dir: &StateDir, id: &str, talk: F) -> std::thread::JoinHandle<()>
where
    F: FnOnce(Listener) -> Fut + Send + 'static,
    Fut: Future<Output = ()>,
{
    let dir = dir.clone();
    let id = id.to_string();
    let (bound_tx, bound_rx) = mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listener = Listener::bind(&dir, &id).expect("the host listens");
            let _ = bound_tx.send(());
            talk(listener).await;
        });
    });
    bound_rx.recv().unwrap();
    handle
}
