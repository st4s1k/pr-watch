use serde_json::Value;

pub struct CardView<'a>(pub &'a Value);

impl CardView<'_> {
    fn text_of(value: &Value) -> String {
        match value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        }
    }

    fn rows(&self, name: &str) -> &[Value] {
        self.0[name].as_array().map_or(&[][..], Vec::as_slice)
    }

    fn joined(first: String, then: &str) -> String {
        match then.is_empty() {
            true => first,
            false => format!("{first} · {then}"),
        }
    }

    fn titled(title: &str, lines: &[String]) -> Option<String> {
        (!lines.is_empty()).then(|| format!("{title}\n{}", lines.join("\n")))
    }

    fn ready(&self) -> Option<String> {
        let line = &self.0["fold"]["line"];
        self.0["fold"].is_object().then(|| {
            let left = Self::text_of(&line["left"]);
            let left = if left.is_empty() {
                left
            } else {
                format!("{left} left")
            };
            format!(
                "ready: {}",
                Self::joined(Self::text_of(&line["state"]), &left)
            )
        })
    }

    fn steps(&self) -> Option<String> {
        let lines: Vec<String> = self
            .rows("steps")
            .iter()
            .map(|step| {
                let said = format!(
                    "  {} {}",
                    Self::text_of(&step["name"]),
                    Self::text_of(&step["word"])
                );
                Self::joined(said, &Self::text_of(&step["doing"]))
            })
            .collect();
        Self::titled("steps:", &lines)
    }

    fn not_ready(&self) -> Option<String> {
        let lines: Vec<String> = self.0["fold"]["rows"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|row| {
                let title = format!("  {}", Self::text_of(&row["title"]));
                Self::joined(title, &Self::text_of(&row["owner"]["said"]))
            })
            .collect();
        Self::titled("not ready:", &lines)
    }

    fn review(&self) -> Option<String> {
        let review = &self.0["review"];
        let count = Self::text_of(&review["count"]);
        if review["running"] == true {
            Some("review: running".into())
        } else if count.is_empty() {
            None
        } else {
            Some(format!("review: {count}"))
        }
    }

    fn switches(&self) -> String {
        let word = |name: &str| if self.0[name] == true { "on" } else { "off" };
        format!(
            "Auto-fix {} · Auto-push {}",
            word("autoFix"),
            word("autoPush")
        )
    }

    fn plan(&self) -> Option<String> {
        let lines: Vec<String> = self
            .rows("plan")
            .iter()
            .map(|one| {
                let text = format!("  {}", Self::text_of(&one["text"]));
                Self::joined(text, &Self::text_of(&one["status"]))
            })
            .collect();
        Self::titled("plan criteria:", &lines)
    }

    pub fn text(&self) -> String {
        let card = self.0;
        let head = format!(
            "PR Watch: {}",
            Self::joined(Self::text_of(&card["word"]), &Self::text_of(&card["mark"]))
        );
        let fact = Self::text_of(&card["fact"]["text"]);
        let parts = [
            Some(head),
            Some(fact).filter(|fact| !fact.is_empty()),
            self.ready(),
            self.steps(),
            self.not_ready(),
            self.review(),
            Some(self.switches()),
            self.plan(),
        ];
        let lines: Vec<String> = parts.into_iter().flatten().collect();
        format!("{}\n", lines.join("\n"))
    }
}
