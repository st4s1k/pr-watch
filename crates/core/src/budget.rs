pub struct Budget {
    pub span: &'static str,
    pub words: &'static str,
    pub limit: &'static str,
    pub ms: f64,
}

pub const BUDGETS: &[Budget] = &[
    Budget {
        span: "github.call",
        words: "A GitHub call",
        limit: "10 s",
        ms: 10_000.0,
    },
    Budget {
        span: "jira.call",
        words: "A Jira call",
        limit: "10 s",
        ms: 10_000.0,
    },
    Budget {
        span: "check.round",
        words: "A check round",
        limit: "2 min",
        ms: 120_000.0,
    },
    Budget {
        span: "session.start",
        words: "Starting a session",
        limit: "30 s",
        ms: 30_000.0,
    },
    Budget {
        span: "session.end",
        words: "Ending a session",
        limit: "1 min",
        ms: 60_000.0,
    },
    Budget {
        span: "queue.step",
        words: "A queue step",
        limit: "5 s",
        ms: 5_000.0,
    },
    Budget {
        span: "window.frame",
        words: "A window frame",
        limit: "0.1 s",
        ms: 100.0,
    },
];

impl Budget {
    pub fn of(table: &'static [Budget], span: &str) -> Option<&'static Budget> {
        table.iter().find(|budget| budget.span == span)
    }

    pub fn ms_of(span: &str) -> Option<f64> {
        Self::of(BUDGETS, span).map(|budget| budget.ms)
    }
}

pub struct Over {
    pub words: &'static str,
    pub limit: &'static str,
    pub ms: f64,
    pub step: Option<(String, f64)>,
    pub pane: Option<(String, f64)>,
}

impl Budget {
    pub fn passed_by(&'static self, ms: f64) -> Option<Over> {
        (ms > self.ms).then_some(Over {
            words: self.words,
            limit: self.limit,
            ms,
            step: None,
            pane: None,
        })
    }
}

#[cfg(test)]
#[path = "tests/budget.rs"]
mod tests;
