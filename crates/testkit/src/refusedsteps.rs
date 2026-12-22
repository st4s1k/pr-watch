use serde_json::Value;

const WEEK: &str = "Steps the guard refused, week of ";

pub struct RefusedStep {
    pub severity: String,
    pub reason: String,
    pub answer: String,
}

pub struct RefusedSteps<'a>(pub &'a [Value]);

impl<'a> RefusedSteps<'a> {
    pub fn weeks(&self) -> impl Iterator<Item = &'a Value> {
        self.0.iter().filter(|record| {
            record["message"]
                .as_str()
                .is_some_and(|message| message.starts_with(WEEK))
        })
    }

    pub fn count(&self) -> i64 {
        self.weeks()
            .filter_map(|record| record["count"].as_i64())
            .sum()
    }

    pub fn find(&self, step: &str) -> RefusedStep {
        self.weeks()
            .find_map(|record| Self::in_week(record, step))
            .unwrap_or_else(|| panic!("no example of {step} in {:?}", self.0))
    }

    pub fn nothing_to_add(&self, step: &str) -> RefusedStep {
        let found = self.find(step);
        assert_eq!(found.severity, "info", "{step}");
        assert!(
            matches!(
                found.reason.as_str(),
                "kept off" | "use instead" | "quotes" | "wrong form" | "shell"
            ),
            "{step}: {}",
            found.reason
        );
        found
    }

    fn in_week(record: &Value, step: &str) -> Option<RefusedStep> {
        let mut reason = "";
        let mut lines = record["detail"].as_str()?.lines();
        while let Some(line) = lines.next() {
            if let Some(example) = line.strip_prefix("- ") {
                if example.contains(step) {
                    let heard = lines.next()?.trim_start();
                    return Some(RefusedStep {
                        severity: record["severity"].as_str()?.into(),
                        reason: reason.into(),
                        answer: heard.split_once(": ")?.1.into(),
                    });
                }
            } else if let Some((name, _)) = line
                .strip_suffix(':')
                .and_then(|heading| heading.rsplit_once(' '))
            {
                reason = name;
            }
        }
        None
    }
}
