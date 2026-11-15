//! What of a paste a chat's session may read: a line that holds a secret is cut, and so is a private key's whole
//! block. It says what it cut, so the chat can tell you. A line is cut when the error record's secret rules blank a
//! value that looks like a secret (long, or letters with digits), or when a rule of its own matches: a password line,
//! an Atlassian token, an AWS key, `curl -u user:pass`.
use prw_errors::Message;

const CUT_LINE: &str = "[a line was cut here: it looked like a secret]";
const CUT_KEY: &str = "[a private key was cut here]";
/// Characters: a plain word shorter than this is no secret.
const SHORT_WORD: usize = 8;

/// A paste after the secret cut: its text and what was cut.
pub struct Cleaned {
    pub text: String,
    pub cut: Vec<String>,
}

impl Cleaned {
    fn secret_looking(piece: &str) -> bool {
        let value = piece
            .rsplit(['=', ':'])
            .next()
            .unwrap_or(piece)
            .trim_matches(['"', '\'']);
        value.len() >= 12
            || (value.len() >= SHORT_WORD
                && value.chars().any(|c| c.is_ascii_digit())
                && value.chars().any(|c| c.is_ascii_alphabetic()))
    }

    fn own_rule(line: &str) -> bool {
        let lowered = line.trim_start().to_lowercase();
        let password = ["password", "passwd", "pwd"].iter().any(|name| {
            lowered
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with([':', '=']))
        });
        let atlassian = line.contains("ATATT")
            && line.split("ATATT").skip(1).any(|rest| {
                rest.chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .count()
                    >= 20
            });
        let curl = line.contains("curl")
            && line
                .split_whitespace()
                .skip_while(|word| *word != "-u" && *word != "--user")
                .nth(1)
                .is_some_and(|auth| auth.contains(':'));
        let aws = line.split("AKIA").skip(1).any(|rest| {
            rest.chars()
                .take(16)
                .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                .count()
                == 16
        });
        password || atlassian || curl || aws
    }

    fn holds_secret(line: &str) -> bool {
        if Self::own_rule(line) {
            return true;
        }
        let blanked = Message(line).redacted();
        if blanked == line {
            return false;
        }
        let kept: Vec<&str> = blanked.split_whitespace().collect();
        line.split_whitespace()
            .filter(|piece| !kept.contains(piece))
            .any(Self::secret_looking)
    }

    /// (the text without secrets, what it cut): a private key block, a password line, any other line with a secret.
    pub fn of(text: &str) -> Cleaned {
        let mut cut = Vec::new();
        let mut kept = Vec::new();
        let (mut keys, mut passwords, mut tokens, mut inside) = (0, 0, 0, false);
        for line in text.split('\n') {
            if line.contains("-----BEGIN") && line.contains("PRIVATE KEY-----") {
                inside = true;
                keys += 1;
                kept.push(CUT_KEY.to_string());
            }
            if inside {
                if line.contains("-----END") {
                    inside = false;
                }
                continue;
            }
            let lowered = line.trim_start().to_lowercase();
            let password = ["password", "passwd", "pwd"].iter().any(|name| {
                lowered
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.trim_start().starts_with([':', '=']))
            });
            if password {
                passwords += 1;
                kept.push(CUT_LINE.to_string());
            } else if Self::holds_secret(line) {
                tokens += 1;
                kept.push(CUT_LINE.to_string());
            } else {
                kept.push(line.to_string());
            }
        }
        if keys > 0 {
            cut.push("a private key".to_string());
        }
        if tokens > 0 {
            cut.push(if tokens == 1 {
                "one line that looked like a token".to_string()
            } else {
                format!("{tokens} lines that looked like a token")
            });
        }
        if passwords > 0 {
            cut.push(if passwords == 1 {
                "a password line".to_string()
            } else {
                format!("{passwords} password lines")
            });
        }
        Cleaned {
            text: kept.join("\n"),
            cut,
        }
    }
}
