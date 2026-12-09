use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::stream::{self, Stream};
use futures_util::StreamExt;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use prw_types::clock;

use crate::app::Shared;
use crate::appwatch::AppHold;
use crate::dataversion::DataVersion;
use crate::slices::Sent;

const LOOK: f64 = 0.25;
const BEAT: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(3);

pub struct Events;

impl Events {
    pub const CARDS: &str = r#"{"kind":"pr"}"#;

    async fn slices_now(shared: &Arc<Shared>) -> Vec<(&'static str, serde_json::Value)> {
        let shared = Arc::clone(shared);
        tokio::task::spawn_blocking(move || Sent::read(&shared))
            .await
            .unwrap_or_default()
    }

    pub async fn watch_db(shared: Arc<Shared>, stop: CancellationToken) {
        let Some(db) = DataVersion::open(&shared.state_dir.db()) else {
            return;
        };
        let mut seen = db.now();
        let mut sent = Sent::default();
        sent.changed(Self::slices_now(&shared).await);
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(clock::real(LOOK)) => {}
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

    pub fn serve(
        hub: &broadcast::Sender<String>,
        stop: CancellationToken,
        hold: Option<AppHold>,
    ) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
        let first = stream::once(async { Ok(Event::default().retry(RETRY).comment("open")) });
        let events = stream::unfold(
            (hub.subscribe(), stop, hold),
            |(mut events, stop, hold)| async move {
                tokio::select! {
                    () = stop.cancelled() => None,
                    heard = events.recv() => match heard {
                        Ok(data) => Some((Ok(Event::default().data(data)), (events, stop, hold))),
                        Err(broadcast::error::RecvError::Lagged(_)) => Some((Ok(Event::default().data(Self::CARDS)), (events, stop, hold))),
                        Err(broadcast::error::RecvError::Closed) => None,
                    },
                }
            },
        );
        Sse::new(first.chain(events)).keep_alive(KeepAlive::new().interval(BEAT))
    }
}
