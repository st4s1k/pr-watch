//! The My PRs band as HTML: its heading, its note and each card's row, drawn from the status by the cards'
//! `mineband`, which the server hands over (`Setup.cards`).
//! A press on a row keeps whether its card is open in the page's small memory (`fold.mine.<repo>#<number>`), so a
//! restart and the phone show the cards as you left them, until a card's word changes. A part of an opened card's
//! Not ready fold (the fold, its optional checks' fold, a row) is kept the same way by its name
//! (`fold.mine.<repo>#<number> <part>`), with no word rule. The page still draws the parts under a row
//! (dashboard/ui/mineband/) until they move here.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Form as Posted, Router};
use prw_core::memory::Memory;
use prw_core::store::Connection;
use prw_core::{clock, store};
use serde_json::{json, Value};

use crate::look::Pages;
use crate::Error;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/my-prs", get(band))
        .route("/my-prs/fold", post(fold))
}

fn fold_key(card: &str) -> String {
    format!("fold.mine.{card}")
}

/// A press on a card's row as the form sends it: the card's key and the state the press gives it, `open=1` or
/// `open=0`. With a `part`, the press is on that part of the card's fold.
#[derive(serde::Deserialize)]
struct Fold {
    key: String,
    open: String,
    #[serde(default)]
    part: String,
}

/// A press that reads right.
struct Press {
    card: String,
    open: bool,
    part: Option<String>,
}

/// What a read of the band can end in besides the band.
enum Refused {
    /// The status has no card of that key.
    NoSuchCard,
    Failed(Error),
}

impl From<Error> for Refused {
    fn from(said: Error) -> Refused {
        Refused::Failed(said)
    }
}

/// The My PRs band, read for the page.
struct MyPrsBand {
    pages: Pages,
}

impl MyPrsBand {
    fn new(pages: Pages) -> Self {
        Self { pages }
    }

    /// The band of the status `answer`, each card open as its kept fold says. A fold kept for a word the card no
    /// longer has is forgotten, so it does not come back with the word: its row is emptied (no row is ever deleted).
    fn band_of(&self, answer: &Value, db: &Connection) -> Result<Value, Error> {
        let read = |card: &str| Memory::on(db).get(&fold_key(card)).ok().flatten();
        let kept = |card: &str| read(card).and_then(|text| serde_json::from_str(&text).ok());
        let band = (self.pages.setup.cards.band)(answer, &kept, clock::now());
        for card in band["stale"].as_array().into_iter().flatten() {
            let key = fold_key(card.as_str().unwrap_or_default());
            Memory::on(db).set(&key, "", clock::now())?;
        }
        Ok(band)
    }

    /// The band as it is now. With `press`, that fold is kept first. It reads the db: off the async thread.
    fn read(&self, press: Option<Press>) -> Result<Value, Refused> {
        let answer = (self.pages.setup.status)().map_err(Error::Server)?;
        let db = store::open(&self.pages.state_dir.db()).map_err(Error::from)?;
        if let Some(Press { card, open, part }) = press {
            let keep =
                (self.pages.setup.cards.fold)(&answer, &card, open).ok_or(Refused::NoSuchCard)?;
            let (key, kept) = match part {
                Some(part) => (fold_key(&format!("{card} {part}")), open.to_string()),
                None => (fold_key(&card), keep.to_string()),
            };
            Memory::on(&db)
                .set(&key, &kept, clock::now())
                .map_err(Error::from)?;
        }
        Ok(self.band_of(&answer, &db)?)
    }

    /// The band's HTML, or why there is none.
    async fn answer(self, press: Option<Press>, local: bool) -> Response {
        let pages = self.pages.clone();
        let read = tokio::task::spawn_blocking(move || self.read(press)).await;
        match read {
            Ok(Ok(band)) => pages.html("my_prs.html", json!({"band": band, "local": local})),
            Ok(Err(Refused::NoSuchCard)) => {
                (StatusCode::NOT_FOUND, "No such card.").into_response()
            }
            Ok(Err(Refused::Failed(said))) => {
                (StatusCode::INTERNAL_SERVER_ERROR, said.to_string()).into_response()
            }
            Err(why) => (StatusCode::INTERNAL_SERVER_ERROR, why.to_string()).into_response(),
        }
    }
}

/// Set by the server's guard on each request: the page is read on the Mac itself, not on the phone's listener.
#[derive(Clone, Copy)]
pub struct Local(pub bool);

/// What the guard said; a request that never passed it is not local.
fn local(said: Option<Extension<Local>>) -> bool {
    said.is_some_and(|Extension(Local(local))| local)
}

/// `GET /my-prs`: the band.
async fn band(State(pages): State<Pages>, said: Option<Extension<Local>>) -> Response {
    MyPrsBand::new(pages).answer(None, local(said)).await
}

/// `POST /my-prs/fold`: keeps the fold and answers the band with it. A second press of the same kind changes nothing.
async fn fold(
    State(pages): State<Pages>,
    said: Option<Extension<Local>>,
    Posted(asked): Posted<Fold>,
) -> Response {
    let open = match asked.open.as_str() {
        "1" => true,
        "0" => false,
        _ => return (StatusCode::BAD_REQUEST, "open is 1 or 0.").into_response(),
    };
    let part = Some(asked.part).filter(|part| !part.is_empty());
    let press = Press {
        card: asked.key,
        open,
        part,
    };
    MyPrsBand::new(pages).answer(Some(press), local(said)).await
}

#[cfg(test)]
#[path = "tests/mine.rs"]
mod tests;
