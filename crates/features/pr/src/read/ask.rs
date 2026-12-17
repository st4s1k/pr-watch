use std::time::{Duration, Instant};

use crate::check::Call;
use crate::Error;
use prw_core::githost::GitHost;
use prw_core::HostError;
use prw_types::clock;
use prw_types::settings::Repo;

pub(super) struct Ask<'a> {
    host: &'a dyn GitHost,
    repo: &'a Repo,
    limit: Duration,
    began: Instant,
    calls: Vec<Call>,
}

impl<'a> Ask<'a> {
    pub fn new(host: &'a dyn GitHost, repo: &'a Repo, limit: Duration) -> Ask<'a> {
        Ask {
            host,
            repo,
            limit,
            began: clock::begin(),
            calls: Vec::new(),
        }
    }

    pub fn timed<T>(
        &mut self,
        name: String,
        read: impl FnOnce(&dyn GitHost, &Repo, Duration) -> Result<T, HostError>,
    ) -> Result<T, Error> {
        let left = self.limit.saturating_sub(self.began.elapsed());
        let start = clock::wall_ms();
        let answer = read(self.host, self.repo, left);
        self.calls.push(Call {
            name,
            start,
            end: clock::wall_ms(),
            tries: 1,
        });
        answer.map_err(|error| self.failed(error))
    }

    pub fn timed_many<I: Sync, T: Send>(
        &mut self,
        items: &[(String, I)],
        read: impl Fn(&dyn GitHost, &Repo, &I, Duration) -> Result<T, HostError> + Sync,
    ) -> Vec<Result<T, Error>> {
        if items.is_empty() {
            return Vec::new();
        }
        let (host, repo, limit, began) = (self.host, self.repo, self.limit, self.began);
        let read = &read;
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let answers: Vec<(Call, Result<T, HostError>)> = std::thread::scope(|scope| {
            let tasks: Vec<_> = items
                .iter()
                .map(|(name, item)| {
                    let dispatch = dispatch.clone();
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            let left = limit.saturating_sub(began.elapsed());
                            let start = clock::wall_ms();
                            let answer = read(host, repo, item, left);
                            let call = Call {
                                name: name.clone(),
                                start,
                                end: clock::wall_ms(),
                                tries: 1,
                            };
                            (call, answer)
                        })
                    })
                })
                .collect();
            tasks
                .into_iter()
                .map(|task| {
                    task.join().unwrap_or_else(|_| {
                        (
                            Call {
                                name: String::new(),
                                start: clock::wall_ms(),
                                end: clock::wall_ms(),
                                tries: 1,
                            },
                            Err(HostError::Said("a read panicked".into())),
                        )
                    })
                })
                .collect()
        });
        answers
            .into_iter()
            .map(|(call, answer)| {
                self.calls.push(call);
                answer.map_err(|error| self.failed(error))
            })
            .collect()
    }

    fn failed(&self, error: HostError) -> Error {
        let repo = self.repo.name.to_string();
        match error {
            HostError::TimedOut if self.began.elapsed() >= self.limit => Error::TimedOut {
                repo,
                limit: limit_text(self.limit),
            },
            HostError::TimedOut => Error::Failed {
                repo,
                why: HostError::TimedOut.to_string(),
            },
            HostError::Garbled { why, .. } => Error::NoJson { repo, why },
            other @ (HostError::NoProgram
            | HostError::NoNode(_)
            | HostError::Gone(_)
            | HostError::NotModified(_)
            | HostError::Said(_)
            | HostError::NotJson
            | HostError::Json { .. }) => Error::Failed {
                repo,
                why: other.to_string(),
            },
        }
    }

    pub fn into_calls(self) -> Vec<Call> {
        self.calls
    }
}

fn limit_text(limit: Duration) -> String {
    let secs = limit.as_secs();
    if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}
