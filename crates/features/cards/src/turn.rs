use prw_pr::lockline::Lock;
use prw_pr::pr::Pr;

use crate::card::{Card, RepoSwitch};
use crate::reviewed::Reviewed;

pub(crate) struct Turn<'a> {
    card: &'a Card,
}

impl<'a> Turn<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    pub(crate) fn lock(&self) -> Option<&'a Lock> {
        if self.card.review.ended_after(self.card.read_at) {
            return None;
        }
        self.card
            .pic
            .reviews
            .iter()
            .rfind(|review| {
                review.mine && review.state == "CHANGES_REQUESTED" && review.lock.is_some()
            })
            .and_then(|review| review.lock.as_ref())
    }

    fn news(&self) -> Option<String> {
        let card = self.card;
        let pic = &card.pic;
        if pic.mine
            || pic.flags.draft
            || card.level == "none"
            || self.lock().is_some()
            || !card.state.takes_a_review()
        {
            return None;
        }
        let who = |login: &str| {
            if login == pic.author {
                card.author_name.clone()
            } else {
                login.to_string()
            }
        };
        let review = &card.review;
        if review.never_ended() {
            return Some(format!("New PR by {}", card.author_name));
        }
        if !review.pass_head.is_empty() && review.pass_head != pic.head_str() {
            return Some(format!("{} pushed new commits", card.author_name));
        }
        let replied: Vec<String> = pic.news().iter().map(|login| who(login)).collect();
        (!replied.is_empty()).then(|| format!("{} replied", replied.join(", ")))
    }

    fn untaken(&self) -> bool {
        self.card.repo_switch == RepoSwitch::Off
            && self.card.review.never_started()
            && self.news().is_some()
    }

    fn settled(&self) -> Option<&'static str> {
        let card = self.card;
        let pic = &card.pic;
        if pic.mine
            || pic.checks.failing > 0
            || pic.main_diff.conflicts
            || !pic.changes_url.is_empty()
            || pic.findings > 0
            || pic.stale_main_red()
        {
            None
        } else if pic.approvals > 0 {
            Some("Approved")
        } else if card.level == "comments"
            && pic.head.is_some()
            && card.review.pass_head == pic.head_str()
        {
            Some("Reviewed · comments only · nothing open")
        } else {
            None
        }
    }

    pub(crate) fn base(&self) -> &'static str {
        match self.card.state {
            _ if self.card.level == "none" => "skipped",
            Pr::Draft | Pr::Held => "done",
            _ if self.untaken() => "skipped",
            Pr::InReview => "me",
            _ if self.news().is_some() => "me",
            _ if self.settled().is_some() => "done",
            _ => "author",
        }
    }

    pub(crate) fn word(&self) -> &'static str {
        let base = self.base();
        let card = self.card;
        if base == "skipped" || card.state.is_set_aside() {
            base
        } else if self.reviewing() {
            "reviewing"
        } else if card.review.queued() {
            "queued"
        } else if base != "done" && card.review.offered_on(card.pic.head_str()) {
            if card.pic.stale_main_red() {
                "author"
            } else {
                "ready"
            }
        } else {
            base
        }
    }

    fn reviewing(&self) -> bool {
        self.card.review.running() || self.lock().is_some()
    }

    fn reviewing_line(&self) -> String {
        self.lock()
            .map_or_else(|| "Reviewing now".into(), Lock::line)
    }

    pub(crate) fn reason(&self, turn: &str) -> String {
        let card = self.card;
        let who = if card.pic.author.is_empty() {
            "the author"
        } else {
            card.author_name.as_str()
        };
        match turn {
            "reviewing" => self.reviewing_line(),
            "skipped" if self.reviewing() => self.reviewing_line(),
            "skipped" if self.untaken() => format!("Not reviewed ({})", card.repo),
            "skipped" => match card.level_why.as_str() {
                "" => "Not reviewed (global)".into(),
                why => format!("Not reviewed ({why})"),
            },
            "ready" => format!(
                "Reviewed at {}: nothing outstanding, ready for your approval",
                card.pic.head_str().get(..7).unwrap_or(card.pic.head_str())
            ),
            "queued"
                if self.base() == "me" && card.review.note["queued"]["waitsForWorker"] == true =>
            {
                self.news()
                    .unwrap_or_else(|| format!("Waits for a free worker · {who}"))
            }
            "queued" | "me" if self.base() == "me" => self
                .news()
                .unwrap_or_else(|| format!("Needs your review · {who}")),
            "done" if card.state == Pr::Held => "Quiet by you".into(),
            "done" if card.state.is_set_aside() => card.word.clone(),
            "done" => self
                .settled()
                .map_or_else(|| card.word.clone(), str::to_string),
            "author"
                if card.pic.stale_main_red()
                    && card.pic.checks.failing == 0
                    && !card.pic.main_diff.conflicts =>
            {
                "Author must update the branch".into()
            }
            _ => card.say(),
        }
    }

    pub(crate) fn quiet_by_hand(&self) -> Option<&'static str> {
        if self.card.state == Pr::Held {
            return Some("back");
        }
        (matches!(self.word(), "me" | "ready" | "author") || self.untaken()).then_some("move")
    }

    pub(crate) fn stage(&self) -> Reviewed {
        let card = self.card;
        if card.pic.merged {
            return Reviewed::Merged;
        }
        if card.pic.closed {
            return Reviewed::Closed;
        }
        match self.word() {
            "reviewing" => Reviewed::ReviewingNow,
            "queued" => Reviewed::Queued,
            "ready" => Reviewed::Ready,
            "me" => Reviewed::YourTurn,
            "author" => Reviewed::AuthorsTurn,
            "skipped" => Reviewed::Skipped,
            _ if card.state == Pr::Draft => Reviewed::Draft,
            _ if card.pic.approvals > 0 => Reviewed::Approved,
            _ => Reviewed::Quiet,
        }
    }
}
