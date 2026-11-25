// A session's settings as the settings tool says them ("" when not said): its model, effort and workflows, and the words a
// build or fix prompt ends with for the model it runs on.
const KEEP_WORKING: &str = "Keep working until everything the user asked for is done, and only stop to ask when you \
can't go on without the user or before a risky step. When the work the user asked for is done and checked, stop \
and report. Don't add new features, docs, or refactors that weren't asked for. If you think one would help, \
mention it at the end instead of doing it.";

const REAL_CHECK: &str = "When you change code that can be run, built, or type-checked, run a real check that \
exercises the change before reporting it done: the project's tests, type-checker, or build, or the changed \
command itself. A syntax-only check, or a check command that failed to start, does not count. Only if no real \
check can run here, say which one you did not run and why instead of reporting the change as done.";

const STOP_AND_REPORT: &str = "When the work the user asked for is done and its checks pass, stop and report. Don't \
start extra rounds of review or hardening on your own, and don't launch reviewer sub-agents unless the user asked \
for a review.";

/// A session's settings as the settings tool says them: "" when not said
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub model: String,
    pub effort: String,
    pub flows: String,
}

impl Settings {
    /// Whether the model is Fable: it has no Antigravity pool
    pub fn is_fable(model: &str) -> bool {
        model.to_lowercase().contains("fable")
    }

    /// The settings of a retry: Opus, high (the maintainer, 2026-10-15: "choose apropriate efforts plz")
    pub fn retry() -> Settings {
        Settings {
            model: "opus".into(),
            effort: "high".into(),
            flows: String::new(),
        }
    }

    /// The lane's settings as the settings tool says them: "default" is Claude Code's own, so not passed
    pub fn of(said: &str) -> Settings {
        let mut words = said.split_whitespace();
        let mut own = || {
            words
                .next()
                .filter(|word| *word != "default")
                .unwrap_or("")
                .to_string()
        };
        let (model, effort) = (own(), own());
        Settings {
            model,
            effort,
            flows: words.collect::<Vec<_>>().join(" "),
        }
    }

    /// "default" for a setting that is not said
    pub fn shown(value: &str) -> &str {
        if value.is_empty() {
            "default"
        } else {
            value
        }
    }

    /// The words a build, fix or retry prompt ends with ("" for none), from the model and effort it runs on (the maintainer,
    /// 2026-10-15: "queue the rest"; specs/model-effort-tree.md): Haiku at any effort and Sonnet at medium or low get the
    /// keep-working and real-check paragraphs; Sonnet at xhigh or max the stop-and-report line; Opus, and Sonnet at high, nothing
    pub fn model_note(&self) -> String {
        let model = self.model.to_lowercase();
        let both = || format!("{KEEP_WORKING}\n\n{REAL_CHECK}");
        if model.contains("haiku") {
            return both();
        }
        if !model.contains("sonnet") {
            return String::new();
        }
        match self.effort.as_str() {
            "medium" | "low" => both(),
            "xhigh" | "max" => STOP_AND_REPORT.to_string(),
            _ => String::new(),
        }
    }
}
