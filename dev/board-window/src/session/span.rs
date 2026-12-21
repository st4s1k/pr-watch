use super::end::End;
use super::rampeak::RamPeak;
use crate::cmds::streamspan::StreamSpan;
use crate::reader::sources::Step;
use std::path::Path;
use tracing::field::Empty;
use tracing::Span;

pub(super) struct SessionSpan;

impl SessionSpan {
    pub(super) fn open(label: &str, item: &str) -> Span {
        let span = tracing::info_span!(
            "session",
            label,
            item = Empty,
            stage = Empty,
            lane = Empty,
            session = Empty,
            source = Empty,
            model = Empty,
            effort = Empty,
            ram_gb = Empty,
            result = Empty,
        );
        if !item.is_empty() {
            span.record("item", item);
        }
        span
    }

    pub(super) fn stage(stage: &str, lane: Option<&str>) {
        let span = Span::current();
        span.record("stage", stage);
        if let Some(lane) = lane {
            span.record("lane", lane);
        }
    }

    pub(super) fn room_wait(label: &str) -> Span {
        tracing::info_span!("wait", "for" = "room", what = label)
    }

    pub(super) fn start_step(step: &str) -> Span {
        tracing::info_span!("start", step, picked = Empty)
    }

    pub(super) fn ran(answer: &str, step: Step, (model, effort): (&str, &str), ram: u64) {
        let span = Span::current();
        span.record(
            "session",
            StreamSpan::session_of(Path::new(answer)).as_str(),
        );
        span.record("source", step.label());
        span.record("model", model);
        span.record("effort", effort);
        if let Some(gb) = RamPeak::gb(ram) {
            span.record("ram_gb", gb);
        }
    }

    pub(super) fn ended(span: &Span, end: &End) {
        let result = if end.stopped {
            "stopped"
        } else if end.result.is_empty() {
            "no result"
        } else {
            &end.result
        };
        span.record("result", result);
    }
}
