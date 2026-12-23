use prw_answers::myprs::Card;

pub struct CardView<'a>(pub &'a Card);

impl CardView<'_> {
    fn joined(first: String, then: &str) -> String {
        if then.is_empty() {
            first
        } else {
            format!("{first} · {then}")
        }
    }

    fn titled(title: &str, lines: &[String]) -> Option<String> {
        (!lines.is_empty()).then(|| format!("{title}\n{}", lines.join("\n")))
    }

    fn ready(&self) -> Option<String> {
        let fold = self.0.fold.as_ref()?;
        let left = fold
            .line
            .left
            .map_or_else(String::new, |n| format!("{n} left"));
        Some(format!(
            "ready: {}",
            Self::joined(fold.line.state.clone(), &left)
        ))
    }

    fn steps(&self) -> Option<String> {
        let lines: Vec<String> = self
            .0
            .steps
            .iter()
            .map(|step| Self::joined(format!("  {} {}", step.name, step.word), &step.doing))
            .collect();
        Self::titled("steps:", &lines)
    }

    fn not_ready(&self) -> Option<String> {
        let rows = self
            .0
            .fold
            .as_ref()
            .map_or(&[][..], |fold| fold.rows.as_slice());
        let lines: Vec<String> = rows
            .iter()
            .map(|row| Self::joined(format!("  {}", row.title), &row.owner.said))
            .collect();
        Self::titled("not ready:", &lines)
    }

    fn review(&self) -> Option<String> {
        let review = self.0.review.as_ref()?;
        if review.running {
            Some("review: running".into())
        } else if review.count.is_empty() {
            None
        } else {
            Some(format!("review: {}", review.count))
        }
    }

    fn switches(&self) -> String {
        let word = |on: bool| if on { "on" } else { "off" };
        format!(
            "Auto-fix {} · Auto-push {}",
            word(self.0.auto.auto_fix),
            word(self.0.auto.auto_push)
        )
    }

    fn plan(&self) -> Option<String> {
        let lines: Vec<String> = self
            .0
            .plan
            .iter()
            .map(|one| Self::joined(format!("  {}", one.text), &one.status))
            .collect();
        Self::titled("plan criteria:", &lines)
    }

    pub fn text(&self) -> String {
        let card = self.0;
        let head = format!(
            "PR Watch: {}",
            Self::joined(card.word.clone(), card.mark.as_str())
        );
        let fact = card
            .fact
            .as_ref()
            .map(|fact| fact.text.clone())
            .filter(|fact| !fact.is_empty());
        let parts = [
            Some(head),
            fact,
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
