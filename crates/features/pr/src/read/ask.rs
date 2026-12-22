use std::time::{Duration, Instant};

use crate::check::Call;
use crate::Error;
use prw_core::githost::GitHost;
use prw_core::HostError;
use prw_types::clock;
use prw_types::clocks::Clock;
use prw_types::settings::Repo;

const READ_SPAN: &str = "github.read";

pub(super) struct Ask<'a> {
    host: &'a dyn GitHost,
    repo: &'a Repo,
    given: Duration,
    limit: Duration,
    began: Instant,
    clock: Option<&'a dyn Clock>,
    calls: Vec<Call>,
}

impl<'a> Ask<'a> {
    pub fn new(host: &'a dyn GitHost, repo: &'a Repo, limit: Duration) -> Ask<'a> {
        Ask {
            host,
            repo,
            given: limit,
            limit,
            began: clock::begin(),
            clock: None,
            calls: Vec::new(),
        }
    }

    pub fn with_clock(mut self, clock: Option<&'a dyn Clock>) -> Self {
        if let Some(clock) = clock {
            self.began = clock.begin();
            self.clock = Some(clock);
        }
        self
    }

    pub fn restart(&mut self, limit: Duration) {
        self.limit = limit;
        self.began = self.clock.map_or_else(clock::begin, Clock::begin);
    }

    pub fn elapsed(&self) -> Duration {
        Self::since(self.clock, self.began)
    }

    fn since(clock: Option<&dyn Clock>, began: Instant) -> Duration {
        clock.map_or_else(
            || began.elapsed(),
            |clock| Duration::from_secs_f64(clock.elapsed(began).max(0.0)),
        )
    }

    fn in_time<T>(answer: Result<T, HostError>, late: bool) -> Result<T, HostError> {
        if late {
            answer.and(Err(HostError::TimedOut))
        } else {
            answer
        }
    }

    pub fn expired(&self) -> bool {
        self.elapsed() >= self.limit
    }

    pub fn timed_out(&self) -> Error {
        Error::TimedOut {
            repo: self.repo.name.to_string(),
            limit: limit_text(self.given),
        }
    }

    pub fn timed<T>(
        &mut self,
        name: String,
        kind: &'static str,
        read: impl FnOnce(&dyn GitHost, &Repo, Duration) -> Result<T, HostError>,
    ) -> Result<T, Error> {
        let left = self.limit.saturating_sub(self.elapsed());
        let start = clock::wall_ms();
        let answer = read(self.host, self.repo, left);
        self.calls
            .push(Self::finished(self.repo, name, kind, start, &answer));
        answer.map_err(|error| self.failed(error))
    }

    pub fn timed_bounded_fail_fast<I: Sync, T: Send>(
        &mut self,
        max_at_once: usize,
        items: &[(String, I)],
        read: impl Fn(&dyn GitHost, &Repo, &I, Duration) -> Result<T, HostError> + Sync,
    ) -> Result<Vec<T>, Error> {
        self.timed_pool(max_at_once, true, items, read)
            .into_iter()
            .collect()
    }

    pub fn timed_bounded<I: Sync, T: Send>(
        &mut self,
        max_at_once: usize,
        items: &[(String, I)],
        read: impl Fn(&dyn GitHost, &Repo, &I, Duration) -> Result<T, HostError> + Sync,
    ) -> Vec<Result<T, Error>> {
        self.timed_pool(max_at_once, false, items, read)
    }

    fn timed_pool<I: Sync, T: Send>(
        &mut self,
        max_at_once: usize,
        stop_on_err: bool,
        items: &[(String, I)],
        read: impl Fn(&dyn GitHost, &Repo, &I, Duration) -> Result<T, HostError> + Sync,
    ) -> Vec<Result<T, Error>> {
        if items.is_empty() {
            return Vec::new();
        }
        if items.len() == 1 {
            let (name, item) = &items[0];
            let left = self.limit.saturating_sub(self.elapsed());
            let start = clock::wall_ms();
            let answer = read(self.host, self.repo, item, left);
            let answer = Self::in_time(answer, !stop_on_err && self.expired());
            self.calls.push(Self::finished(
                self.repo,
                name.clone(),
                name.as_str(),
                start,
                &answer,
            ));
            return vec![answer.map_err(|error| self.failed(error))];
        }
        let (host, repo, limit, began, clock) =
            (self.host, self.repo, self.limit, self.began, self.clock);
        let read = &read;
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let workers = items.len().min(max_at_once.max(1));
        let next = std::sync::atomic::AtomicUsize::new(workers);
        let failed = std::sync::atomic::AtomicBool::new(false);
        let mut collected: Vec<(usize, Call, Result<T, HostError>)> = std::thread::scope(|scope| {
            let tasks: Vec<_> = (0..workers)
                .map(|worker_id| {
                    let dispatch = dispatch.clone();
                    let next = &next;
                    let failed = &failed;
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            let mut out = Vec::new();
                            let mut at = worker_id;
                            loop {
                                if stop_on_err && failed.load(std::sync::atomic::Ordering::Acquire)
                                {
                                    break;
                                }
                                let Some((name, item)) = items.get(at) else {
                                    break;
                                };
                                let left = limit.saturating_sub(Self::since(clock, began));
                                let start = clock::wall_ms();
                                let answer = read(host, repo, item, left);
                                let late = !stop_on_err && Self::since(clock, began) >= limit;
                                let answer = Self::in_time(answer, late);
                                let call = Self::finished(
                                    repo,
                                    name.clone(),
                                    name.as_str(),
                                    start,
                                    &answer,
                                );
                                let is_err = answer.is_err();
                                out.push((at, call, answer));
                                if stop_on_err && is_err {
                                    failed.store(true, std::sync::atomic::Ordering::Release);
                                    break;
                                }
                                at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                            out
                        })
                    })
                })
                .collect();
            tasks
                .into_iter()
                .flat_map(|task| task.join().unwrap_or_default())
                .collect()
        });
        collected.sort_by_key(|(at, _, _)| *at);
        let mut ordered: Vec<Option<Result<T, Error>>> = (0..items.len()).map(|_| None).collect();
        for (at, call, answer) in collected {
            self.calls.push(call);
            ordered[at] = Some(answer.map_err(|error| self.failed(error)));
        }
        ordered
            .into_iter()
            .map(|item| {
                item.unwrap_or_else(|| Err(self.failed(HostError::Said("a read panicked".into()))))
            })
            .collect()
    }

    fn finished<T>(
        repo: &Repo,
        name: String,
        kind: &str,
        start: i64,
        answer: &Result<T, HostError>,
    ) -> Call {
        let end = clock::wall_ms();
        tracing::info!(
            target: "spans",
            span = READ_SPAN,
            repo = %repo.name,
            read = kind,
            ms = end - start,
            ok = answer.is_ok(),
            why = answer.as_ref().err().map(Self::why),
        );
        Call {
            name,
            start,
            end,
            tries: 1,
        }
    }

    fn why(error: &HostError) -> &'static str {
        if matches!(error, HostError::TimedOut) {
            "timeout"
        } else {
            "failed"
        }
    }

    fn failed(&self, error: HostError) -> Error {
        let repo = self.repo.name.to_string();
        let reach = error.reach();
        let network = error.is_network();
        match error {
            HostError::TimedOut if self.expired() => self.timed_out(),
            HostError::TimedOut => Error::Failed {
                repo,
                why: HostError::TimedOut.to_string(),
                reach,
                network,
            },
            HostError::Garbled { why, .. } => Error::NoJson { repo, why },
            other @ (HostError::NoProgram
            | HostError::LoginUnknown
            | HostError::Halted(_)
            | HostError::Unreached { .. }
            | HostError::NoNode(_)
            | HostError::Gone(_)
            | HostError::NotModified(_)
            | HostError::Said(_)
            | HostError::NotJson
            | HostError::Json { .. }) => Error::Failed {
                repo,
                why: other.to_string(),
                reach,
                network,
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
