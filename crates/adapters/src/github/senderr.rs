use crate::httpbody::BodyError;
use prw_core::process::Failed;
use prw_core::reach::Reach;

pub(super) struct SendErr {
    pub status: Option<u16>,
    pub why: &'static str,
    pub left: Option<u64>,
    pub failed: Failed,
}

impl SendErr {
    pub(super) fn from_reqwest(host: &str, why: &reqwest::Error) -> SendErr {
        SendErr {
            status: None,
            why: Self::reqwest_why(why),
            left: None,
            failed: Self::failed(host, why),
        }
    }

    pub(super) fn body(host: &str, status: u16, why: &BodyError) -> SendErr {
        match why {
            BodyError::TooLarge { limit } => SendErr {
                status: Some(status),
                why: "http",
                left: None,
                failed: Failed::Said(format!("the answer from {host} exceeded {limit} bytes")),
            },
            BodyError::Read(err) => {
                let timeout = why.is_timeout();
                SendErr {
                    status: Some(status),
                    why: if timeout { "timeout" } else { "closed" },
                    left: None,
                    failed: if timeout {
                        Failed::TimedOut
                    } else {
                        Failed::Reach {
                            reach: Reach::Lost,
                            why: format!("no answer from {host}: {err}"),
                        }
                    },
                }
            }
        }
    }

    fn reqwest_why(why: &reqwest::Error) -> &'static str {
        if why.is_builder() {
            "http"
        } else if why.is_connect() {
            "connect"
        } else if why.is_timeout() {
            "timeout"
        } else {
            "closed"
        }
    }

    fn failed(host: &str, why: &reqwest::Error) -> Failed {
        if why.is_builder() {
            Failed::Said(format!("refused request to {host}: {why}"))
        } else if why.is_connect() {
            let line = if why.is_timeout() {
                format!("could not reach {host}")
            } else {
                format!("error connecting to {host}: {why}")
            };
            Failed::Reach {
                reach: Reach::Offline,
                why: line,
            }
        } else if why.is_timeout() {
            Failed::TimedOut
        } else {
            Failed::Reach {
                reach: Reach::Lost,
                why: format!("no answer from {host}: {why}"),
            }
        }
    }
}
