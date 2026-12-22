pub struct QuietStart;

impl QuietStart {
    pub const ENV: [(&'static str, &'static str); 7] = [
        ("DISABLE_TELEMETRY", "1"),
        ("DISABLE_ERROR_REPORTING", "1"),
        ("DISABLE_FEEDBACK_COMMAND", "1"),
        ("DISABLE_BUG_COMMAND", "1"),
        ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "1"),
        ("DO_NOT_TRACK", "1"),
        ("CLAUDE_CODE_ENABLE_CFC", "0"),
    ];
}
