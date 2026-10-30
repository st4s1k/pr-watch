//! GET /api/stream: Server-Sent Events, one small event per change, from a broadcast channel. A one-shot prw word's
//! write is seen by SQLite's `data_version`, read twice a second; no file is watched.
use std::convert::Infallible;
use std::path::PathBuf;
use std::time::Duration;

use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::stream::{self, Stream};
use prw_core::store;
use tokio::sync::{broadcast, watch};

/// What a page reads on any change of the cards.
pub const CARDS: &str = r#"{"kind":"pr"}"#;
const LOOK: Duration = Duration::from_millis(500);
const BEAT: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(3);

fn version(conn: &store::Connection) -> i64 {
    conn.query_row("PRAGMA data_version", [], |row| row.get(0))
        .unwrap_or(0)
}

/// Looks at the db twice a second and sends a cards event when another connection wrote.
pub async fn watch_db(
    db: PathBuf,
    hub: broadcast::Sender<String>,
    mut stop: watch::Receiver<bool>,
) {
    let Ok(conn) = store::open(&db) else {
        return;
    };
    let mut seen = version(&conn);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tokio::time::sleep(LOOK) => {}
        }
        let now = version(&conn);
        if now != seen {
            seen = now;
            let _ = hub.send(CARDS.into());
        }
    }
}

/// The page's stream: the events as they come, a comment line every 15 s, until the other end goes away or `stop`.
pub fn serve(
    hub: &broadcast::Sender<String>,
    stop: watch::Receiver<bool>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let first = stream::once(async { Ok(Event::default().retry(RETRY).comment("open")) });
    let events = stream::unfold(
        (hub.subscribe(), stop),
        |(mut events, mut stop)| async move {
            tokio::select! {
                _ = stop.changed() => None,
                heard = events.recv() => match heard {
                    Ok(data) => Some((Ok(Event::default().data(data)), (events, stop))),
                    // a page that read nothing for a while reads everything once back
                    Err(broadcast::error::RecvError::Lagged(_)) => Some((Ok(Event::default().data(CARDS)), (events, stop))),
                    Err(broadcast::error::RecvError::Closed) => None,
                },
            }
        },
    );
    use futures_util::StreamExt;
    Sse::new(first.chain(events)).keep_alive(KeepAlive::new().interval(BEAT))
}
