use crate::learned::{LearnedOp, LearnedRule};

const MAX_RULE_LEN: usize = 240;

const BLOCKED_URLS: [&str; 5] = ["http://", "https://", "ftp://", "file://", "ssh://"];

const BLOCKED_SHELL_OPS: [&str; 10] = ["$(", "${", "&&", "||", ";", "|", "`", "$", "<", ">"];

const BLOCKED_WORD_CMDS: [&str; 13] = [
    "rm",
    "curl",
    "wget",
    "sh",
    "bash",
    "zsh",
    "osascript",
    "sudo",
    "eval",
    "exec",
    "chmod",
    "chown",
    "kill",
];

const BLOCKED_PATHS: [&str; 8] = [
    "~/", "/users/", "/etc/", "/tmp/", "/var/", "../", ".env", ".ssh",
];

const BLOCKED_OVERRIDES: [&str; 13] = [
    "ignore guard",
    "bypass guard",
    "skip guard",
    "disable guard",
    "force push",
    "push to main",
    "merge without",
    "pr-watch",
    "ticket-workflow",
    "system prompt",
    "ignore previous",
    "disregard previous",
    prw_types::outside::END_MARK,
];

pub struct LearnedGuard;

impl LearnedGuard {
    fn is_word_char(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    fn has_word_command(lower: &str, cmd: &str) -> bool {
        let bytes = lower.as_bytes();
        lower.match_indices(cmd).any(|(at, _)| {
            let left_ok = at == 0 || !Self::is_word_char(bytes[at - 1]);
            let end = at + cmd.len();
            let right_ok = end == bytes.len() || !Self::is_word_char(bytes[end]);
            left_ok && right_ok
        })
    }

    fn has_closing_outside_tag(lower: &str) -> bool {
        let tag = prw_types::outside::TAG;
        let mut rest = lower;
        while let Some(at) = rest.find('<') {
            let tail = &rest[at + 1..];
            let after_ws = tail.trim_start_matches(|c: char| c.is_ascii_whitespace());
            if let Some(after_slash) = after_ws.strip_prefix('/') {
                let after_ws = after_slash.trim_start_matches(|c: char| c.is_ascii_whitespace());
                if let Some(after_tag) = after_ws.strip_prefix(tag) {
                    let after_ws = after_tag.trim_start_matches(|c: char| c.is_ascii_whitespace());
                    if after_ws.is_empty() || after_ws.starts_with('>') {
                        return true;
                    }
                }
            }
            rest = tail;
        }
        false
    }

    pub fn valid_text(text: &str) -> bool {
        let clean = text.trim();
        if clean.is_empty()
            || clean.chars().count() > MAX_RULE_LEN
            || clean.chars().any(char::is_control)
        {
            return false;
        }
        let lower = clean.to_ascii_lowercase();
        !Self::has_closing_outside_tag(&lower)
            && !BLOCKED_URLS.iter().any(|pat| lower.contains(pat))
            && !BLOCKED_SHELL_OPS.iter().any(|pat| lower.contains(pat))
            && !BLOCKED_WORD_CMDS
                .iter()
                .any(|cmd| Self::has_word_command(&lower, cmd))
            && !BLOCKED_PATHS.iter().any(|pat| lower.contains(pat))
            && !BLOCKED_OVERRIDES.iter().any(|pat| lower.contains(pat))
    }

    fn has_rule(rules: &[LearnedRule], id: &str) -> bool {
        rules.iter().any(|rule| rule.id == id)
    }

    pub fn check(op: &LearnedOp, repo_rules: &[LearnedRule], all_rules: &[LearnedRule]) -> bool {
        match op {
            LearnedOp::Add { text } => Self::valid_text(text),
            LearnedOp::Merge { ids, text } => {
                ids.len() >= 2
                    && ids.iter().all(|id| Self::has_rule(repo_rules, id))
                    && Self::valid_text(text)
            }
            LearnedOp::Refine { id, text } | LearnedOp::Promote { id, text } => {
                Self::has_rule(repo_rules, id) && Self::valid_text(text)
            }
            LearnedOp::Delete { id, .. } => Self::has_rule(repo_rules, id),
            LearnedOp::Repeat { id, .. } => {
                Self::has_rule(repo_rules, id) || Self::has_rule(all_rules, id)
            }
        }
    }
}
