//! gh: only the reads the kind may do. A merge, a review, a comment or any change through the API is PR Watch's.
use crate::limits::Limits;

const SENDS: [&str; 6] = ["-f", "-F", "--field", "--raw-field", "--input", "-X"];

pub fn check(args: &[String], limits: &Limits) -> Result<(), String> {
    let line = args
        .iter()
        .take(2)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    if line.starts_with("pr merge") || line.starts_with("pr review") {
        return Err("PR Watch merges and reviews, you do not".into());
    }
    let allowed = limits
        .spec
        .gh
        .iter()
        .any(|read| line == *read || (*read == "api" && line.starts_with("api")));
    if !allowed {
        return Err(format!(
            "gh {line} is not one of your reads. You may run: gh {}",
            limits.spec.gh.join(", gh ")
        ));
    }
    if args.first().is_some_and(|first| first == "api") {
        let writes = args.iter().any(|arg| {
            SENDS.contains(&arg.as_str())
                || arg.starts_with("--method")
                || arg.starts_with("-X")
                || arg.contains("mutation")
        });
        if writes {
            return Err("gh api only reads for you: no -X, -f, -F, --input or mutation".into());
        }
    }
    Ok(())
}
