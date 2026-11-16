//! GET /api/stream: Server-Sent Events, one small event per change, from a broadcast channel. A one-shot prw word's
//! write is seen by SQLite's `data_version`, read twice a second; no file is watched. A change sends the slices that
//! changed (slices.rs: the error toasts, the reviewing cards' locks), then the cards event.
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::stream::{self, Stream};
use tokio::sync::{broadcast, watch};

use prw_core::clock;

use crate::app::Shared;
use crate::appwatch::AppHold;
use crate::dataversion::DataVersion;
use crate::slices::Sent;

/// How often the db is looked at, in the clock's seconds: a slowed clock (`PRW_TIME_SCALE`) slows the look too.
const LOOK: f64 = 0.5;
const BEAT: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(3);

/// The stream of changes the page listens to.
pub struct Events;

impl Events {
    /// What a page reads on any change of the cards.
    pub const CARDS: &str = r#"{"kind":"pr"}"#;

    /// Each slice now, read off the async thread.
    async fn slices_now(shared: &Arc<Shared>) -> Vec<(&'static str, serde_json::Value)> {
        let shared = shared.clone();
        tokio::task::spawn_blocking(move || Sent::read(&shared))
            .await
            .unwrap_or_default()
    }

    /// Looks at the db twice a second and, when another connection wrote, sends the slices that changed and a cards event.
    pub async fn watch_db(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
        let Some(db) = DataVersion::open(&shared.state_dir.db()) else {
            return;
        };
        let mut seen = db.now();
        let mut sent = Sent::default();
        // what a page reads when it opens: no event for it
        sent.changed(Self::slices_now(&shared).await);
        loop {
            tokio::select! {
                _ = stop.changed() => return,
                _ = tokio::time::sleep(clock::real(LOOK)) => {}
            }
            let now = db.now();
            if now != seen {
                seen = now;
                for event in sent.changed(Self::slices_now(&shared).await) {
                    let _ = shared.hub.send(event);
                }
                let _ = shared.hub.send(Self::CARDS.into());
            }
        }
    }

    /// The page's stream: the events as they come, a comment line every 15 s, until the other end goes away or `stop`. The app's stream
    /// (`app=1`) keeps its `hold` while it is open.
    pub fn serve(
        hub: &broadcast::Sender<String>,
        stop: watch::Receiver<bool>,
        hold: Option<AppHold>,
    ) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
        let first = stream::once(async { Ok(Event::default().retry(RETRY).comment("open")) });
        let events = stream::unfold(
            (hub.subscribe(), stop, hold),
            |(mut events, mut stop, hold)| async move {
                tokio::select! {
                    _ = stop.changed() => None,
                    heard = events.recv() => match heard {
                        Ok(data) => Some((Ok(Event::default().data(data)), (events, stop, hold))),
                        // a page that read nothing for a while reads everything once back
                        Err(broadcast::error::RecvError::Lagged(_)) => Some((Ok(Event::default().data(Self::CARDS)), (events, stop, hold))),
                        Err(broadcast::error::RecvError::Closed) => None,
                    },
                }
            },
        );
        use futures_util::StreamExt;
        Sse::new(first.chain(events)).keep_alive(KeepAlive::new().interval(BEAT))
    }
}
