use serde_json::json;

use super::Error;
use crate::checkline::CheckLine;

#[test]
fn the_first_runs_errors_keep_their_words() {
    let failed = json!({"steps": [{"state": "failed", "lines": [
        {"text": "acme/api: Not Found"}, {"text": "acme/web: Not Found"}]}]});
    let said = CheckLine {
        steps: &failed,
        said: "did not run",
    }
    .result()
    .unwrap_err()
    .to_string();
    assert_eq!(said, "acme/api: Not Found; acme/web: Not Found");
    let silent = json!({"steps": [{"state": "failed", "lines": []}]});
    let said = CheckLine {
        steps: &silent,
        said: "did not run",
    }
    .result()
    .unwrap_err()
    .to_string();
    assert_eq!(said, "did not run");
    assert_eq!(Error::NoGh.to_string(), "gh is not installed");
    let cannot = Error::from(std::io::Error::other("no such file"));
    assert_eq!(cannot.to_string(), "gh cannot run: no such file");
}
