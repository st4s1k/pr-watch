//! The words of the review queue: `prw review-now <repo> <pr>`, `prw review-stop <repo> <pr>` and `prw queue-order
//! [<repo>#<pr> ... | --auto]`. They say what the page's presses say, in one line; what they do is in prw-reviews.
use std::path::Path;

use prw_core::table::Registry;
use prw_core::wire::{refused, usage, Args, Reply};
use prw_core::{clock, paths, settings, store};
use prw_pr::engine::Ctx;
use prw_push::number;
use prw_reviews::press::{self, Said};
use serde_json::{json, Value};

pub fn answers(word: &str) -> bool {
    [
        "review-now",
        "review-mine",
        "mine-review-on",
        "mine-review-off",
        "review-stop",
        "queue-order",
    ]
    .contains(&word)
}

fn line(said: Said) -> Reply {
    if said.ok {
        Ok(format!("{}\n", said.message))
    } else {
        Err(refused(said.message))
    }
}

pub fn run(state_dir: &Path, registry: &Registry, word: &str, args: &Args, rest: &[&str]) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    let on = |pr: &str, repo: &str| -> Result<Value, _> {
        Ok::<_, prw_core::wire::Failure>(json!({"repo": repo, "pr": number(pr)?}))
    };
    match (word, rest) {
        ("review-now" | "review-mine", [repo, pr]) => {
            line(press::now(&mut ctx, state_dir, &on(pr, repo)?))
        }
        ("mine-review-on" | "mine-review-off", []) => {
            let on = word == "mine-review-on";
            settings::put(state_dir, &["auto_review", "mine", "on"], json!(on)).map_err(usage)?;
            Ok(format!("Private review is {}\n", if on { "on" } else { "off" }))
        }
        ("review-stop", [repo, pr]) => line(press::stop(&mut ctx, state_dir, &on(pr, repo)?)),
        ("queue-order", []) if args.has("--auto") => {
            line(press::order(&mut ctx, state_dir, &json!({"reset": true})))
        }
        ("queue-order", []) => Ok(press::listed(&ctx, state_dir)
            .iter()
            .map(|key| format!("{key}\n"))
            .collect()),
        ("queue-order", keys) => line(press::order(&mut ctx, state_dir, &json!({"order": keys}))),
        _ => Err(usage(format!(
            "that is not how prw {word} is written: prw review-now|review-mine <repo> <pr>, prw mine-review-on|mine-review-off, prw review-stop <repo> <pr>, prw queue-order [<repo>#<pr> ... | --auto]"
        ))),
    }
}
