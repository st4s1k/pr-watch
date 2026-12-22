use lazy_regex::regex;
use serde_json::Value;

pub const COPY: &str = "st4s1k/pr-watch";

const TESTS_FAILED: &str = "test run failed";

pub struct Step {
    pub name: String,
    pub conclusion: String,
}

impl Step {
    pub fn all_of(job: &Value) -> Vec<Step> {
        let word = |step: &Value, key: &str| step[key].as_str().unwrap_or("").to_string();
        job["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|step| Step {
                name: word(step, "name"),
                conclusion: word(step, "conclusion"),
            })
            .collect()
    }
}

pub fn first_error(steps: &[Step], log: &str) -> String {
    let step = steps
        .iter()
        .find(|s| s.conclusion == "failure")
        .map_or("", |s| s.name.as_str());
    let lines: Vec<String> = log
        .split('\n')
        .map(|l| regex!(r"^\S+Z\s+").replace(l, "").trim_end().to_string())
        .collect();
    let what = match lines.iter().position(|l| l.starts_with("error")) {
        Some(at) => {
            let place = lines
                .iter()
                .skip(at + 1)
                .take(5)
                .find(|l| l.trim_start().starts_with("-->"));
            let file = place.map(|l| {
                regex!(r"(:\d+):\d+$")
                    .replace(l.trim_start().trim_start_matches("-->").trim_start(), "$1")
                    .to_string()
            });
            let error = regex!(r"^error(\[\w+\])?:\s*")
                .replace(&lines[at], "")
                .to_string();
            file.filter(|f| !f.is_empty())
                .map_or(error.clone(), |f| format!("{error}, {f}"))
        }
        None => lines
            .iter()
            .find_map(|l| l.strip_prefix("##[error]"))
            .unwrap_or("")
            .to_string(),
    };
    [step, what.as_str()]
        .iter()
        .filter(|w| !w.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(": ")
}

pub fn error_beside_tests(steps: &[Step], log: &str, names_tests: bool) -> Option<String> {
    let first = first_error(steps, log);
    let only_the_tests = names_tests && first.ends_with(TESTS_FAILED);
    (!first.is_empty() && !only_the_tests).then_some(first)
}
