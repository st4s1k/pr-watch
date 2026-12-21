use std::fmt::Display;

use prw_answers::slices::Slices;
use tokio::task::JoinError;

use crate::tasks::Tasks;

#[derive(Debug, Default, PartialEq)]
pub struct FailedRead {
    pub found: Box<Slices>,
    pub why: String,
}

impl FailedRead {
    pub fn new(found: Slices, why: impl Display) -> FailedRead {
        FailedRead {
            found: Box::new(found),
            why: why.to_string(),
        }
    }

    pub fn ended(ended: JoinError) -> FailedRead {
        let why = if ended.is_panic() {
            Tasks::panic_detail(ended)
        } else {
            ended.to_string()
        };
        FailedRead::new(Slices::default(), why)
    }
}
