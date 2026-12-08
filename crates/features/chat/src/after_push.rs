use prw_store::chat::Chat;
use prw_store::pushoutcome::PushOutcome;
use prw_store::store::Connection;
use serde_json::{json, Value};

pub(crate) const AFTER_PUSH: &str = "after_push";
const PUSHED: &str = "pushed";
const SHORT: usize = 7;

pub(crate) struct Due {
    pub n: i64,
    pub session_line: String,
    pub thread_line: String,
    pub unsaid: Option<Value>,
}

pub(crate) struct AfterPush;

impl AfterPush {
    pub(crate) fn due(conn: &Connection, chat: &Chat) -> Vec<Due> {
        Chat::messages(conn, &chat.id, 0)
            .iter()
            .filter_map(|message| Self::of(conn, message))
            .collect()
    }

    fn of(conn: &Connection, message: &Value) -> Option<Due> {
        let left = &message["fields"][AFTER_PUSH];
        let (pr, since) = (left["pr"].as_str()?, left["since"].as_i64()?);
        let outcome = PushOutcome::of(conn, pr).filter(|outcome| outcome.at >= since)?;
        let (n, step) = (message["n"].as_i64()?, message["text"].as_str()?);
        let (thread_line, session_line) = Self::lines(pr, &outcome, step);
        let unsaid = (left["said"].as_i64() != Some(outcome.at)).then(|| {
            let mut said = left.clone();
            said["said"] = json!(outcome.at);
            said
        });
        Some(Due {
            unsaid,
            n,
            session_line: Self::one_line(&session_line),
            thread_line: Self::one_line(&thread_line),
        })
    }

    fn lines(pr: &str, outcome: &PushOutcome, step: &str) -> (String, String) {
        if outcome.word == PUSHED {
            let head = outcome.head.get(..SHORT).unwrap_or(&outcome.head);
            let landed = format!("PR Watch pushed {pr} at {head}.");
            return (
                format!("{landed} Its session does the step left for after the push."),
                format!("{landed} Do now the step you left for after this push: {step}"),
            );
        }
        let refused = format!("PR Watch did not push {pr}: {}.", outcome.why);
        (
            format!("{refused} The step left for after the push is not done."),
            format!(
                "{refused} The step you left for after the push is not done: {}. Tell your user in this chat, and leave it again with `--after-push` if it still holds.",
                step.trim_end_matches('.')
            ),
        )
    }

    fn one_line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}
