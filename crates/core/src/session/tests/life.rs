use std::io;

use serde_json::json;

use crate::session::{ClientError, Life};

#[test]
fn life_of_maps_each_info_outcome() {
    assert_eq!(Life::of(&Ok(json!({"id": "s1"}))), Life::There);
    assert_eq!(
        Life::of(&Err(ClientError::NotRunning("s1".into()))),
        Life::Gone
    );
    assert_eq!(
        Life::of(&Err(ClientError::Session {
            id: "s1".into(),
            why: io::Error::new(io::ErrorKind::TimedOut, "no answer in 10s"),
        })),
        Life::Silent
    );
    assert_eq!(
        Life::of(&Err(ClientError::BadAnswer {
            id: "s1".into(),
            why: serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
        })),
        Life::Silent
    );
    assert_eq!(
        Life::of(&Err(ClientError::NotAHost("s1".into()))),
        Life::Silent
    );
    assert_eq!(
        Life::of(&Err(ClientError::Older("s1".into()))),
        Life::Silent
    );
    assert_eq!(
        Life::of(&Err(ClientError::NoAnswer("s1".into()))),
        Life::Silent
    );
    assert_eq!(
        Life::of(&Err(ClientError::NotTakingInput("s1".into()))),
        Life::Silent
    );
}
