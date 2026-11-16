// The dev chat's quiz words check (held.rs holds the quiz once with these lines): the maintainer sees the screen, not the
// code, so a question, label or description with a backtick, `::`, a code file name, a snake_case word, `fn`, a `()` call, or
// an option named by a dig's letters goes back once (2026-11-09 12:28: "I don't know what A B C D means"; 2026-11-16: an
// option "judge it with `reader/done.rs` timing").
use regex::Regex;
use serde_json::Value;

const SAY: &str = "quiz-words: say what the maintainer will see, not code words";

/// The words of a quiz that the maintainer cannot read
pub struct QuizWords;

impl QuizWords {
    /// One held line per question, label or description with a code word, and per option named by a letter
    pub fn lines(input: &Value) -> Vec<String> {
        let code = Regex::new(r"(?i)`|::|\b[\w/-]+\.(rs|ts|js|json|toml)\b|\b[a-z][a-z0-9]*(_[a-z0-9]+)+\b|\bfn\b|\w\(\)").expect("pattern");
        let named = Regex::new(r"^(Option )?[A-F]\d?(\+[A-F]\d?)*([:)]| \(|$)").expect("pattern");
        let mut out = Vec::new();
        for q in input["questions"].as_array().into_iter().flatten() {
            out.extend(q["question"].as_str().filter(|t| code.is_match(t)).map(|t| format!("{SAY} (\"{t}\")")));
            for o in q["options"].as_array().into_iter().flatten() {
                if let Some(label) = o["label"].as_str() {
                    if named.is_match(label) {
                        out.push(format!("{SAY}: option \"{label}\" is named by a letter, say what the press does instead"));
                    }
                }
                let words = ["label", "description"].into_iter().filter_map(|k| o[k].as_str()).filter(|t| code.is_match(t));
                out.extend(words.map(|t| format!("{SAY} (\"{t}\")")));
            }
        }
        out
    }
}
