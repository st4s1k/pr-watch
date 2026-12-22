use std::fs;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use prw_answers::look::{Look, LookSaved};
use prw_answers::refusal::Refusal;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use super::LookPress;
use crate::runtime::tests::{a_started_runtime, Jobs};
use crate::runtime::AppRuntime;

const KEPT: &str = r#"{"motion":"reduce","mode":"dark","darkTheme":"nord"}"#;

async fn keep(runtime: &Arc<AppRuntime>, text: &'static str) {
    runtime
        .job(move |db| Keep::on(db).serve_put("ui", text))
        .await
        .unwrap()
        .unwrap();
}

async fn kept(runtime: &Arc<AppRuntime>) -> Option<String> {
    runtime
        .job(|db| Keep::on(db).serve_get("ui"))
        .await
        .unwrap()
        .unwrap()
}

pub(crate) async fn stored_as(runtime: &Arc<AppRuntime>, sql_type: &'static str) {
    let change = format!("UPDATE serve SET value = CAST(value AS {sql_type}) WHERE name = 'ui'");
    runtime
        .job(move |db: &mut Db| {
            db.write::<(), Failure>(|tx| {
                tx.exec(&change, [])?;
                Ok(())
            })
        })
        .await
        .unwrap()
        .unwrap();
}

fn save(
    runtime: &Arc<AppRuntime>,
    look: Look,
) -> tokio::task::JoinHandle<Result<LookSaved, Refusal>> {
    let rt = Arc::clone(runtime);
    tokio::task::spawn_blocking(move || LookPress::save_typed(&rt, &look))
}

fn light_theme() -> Look {
    Look {
        light_theme: Some("latte".into()),
        ..Look::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_is_refused_and_keeps_the_other_choices_when_the_kept_look_cannot_be_read() {
    let (dir, runtime) = a_started_runtime("prw-look-unread").await;
    keep(&runtime, KEPT).await;
    stored_as(&runtime, "BLOB").await;

    let answer = save(&runtime, light_theme()).await.unwrap();

    stored_as(&runtime, "TEXT").await;
    let after = kept(&runtime).await;
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(after.as_deref(), Some(KEPT));
    let refusal = answer.expect_err("a save over a look that cannot be read answered OK");
    assert!(refusal.words.starts_with("not kept: "), "{refusal:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_saves_that_wait_together_keep_both_choices() {
    let (dir, runtime) = a_started_runtime("prw-look-together").await;
    let (busy_tx, busy_rx) = mpsc::sync_channel(1);
    let (free_tx, free_rx) = mpsc::sync_channel::<()>(1);
    let rt = Arc::clone(&runtime);
    let holding = tokio::task::spawn_blocking(move || {
        rt.job_blocking(move |_| {
            busy_tx.send(()).unwrap();
            free_rx.recv().unwrap();
        })
    });
    busy_rx.recv().unwrap();

    let mode = save(
        &runtime,
        Look {
            mode: Some("light".into()),
            ..Look::default()
        },
    );
    let theme = save(&runtime, light_theme());
    tokio::time::sleep(Duration::from_millis(200)).await;
    free_tx.send(()).unwrap();
    holding.await.unwrap().unwrap();
    mode.await.unwrap().unwrap();
    theme.await.unwrap().unwrap();

    let look = LookPress::look_typed(&runtime.state_dir);
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(look.mode.as_deref(), Some("light"));
    assert_eq!(look.light_theme.as_deref(), Some("latte"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_over_a_kept_text_that_does_not_parse_starts_from_an_empty_look() {
    let (dir, runtime) = a_started_runtime("prw-look-not-json").await;
    keep(&runtime, "not json").await;

    let answer = save(&runtime, light_theme()).await.unwrap();

    let look = LookPress::look_typed(&runtime.state_dir);
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(answer.unwrap().ui, light_theme());
    assert_eq!(look, light_theme());
}
