use crate::folds::Folds;
use crate::myprs::{Band, Card, Group, Sub};
use crate::ticketbranch::{Branch, Kid};
use eframe::egui::{vec2, IdSalt, Pos2, Rangef, Rect, Ui};
use prw_ui::theme;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub enum PrLine<'a> {
    Story {
        group: &'a Group,
        open: bool,
    },
    Subtask {
        sub: &'a Sub,
        open: bool,
        holds_prs: bool,
    },
    Pr {
        card: &'a Card,
        level: u8,
    },
}

impl PrLine<'_> {
    pub const SUBTASK_HIGH: f32 = theme::ROW + 2.0 * theme::ROW_PAD;
    pub const PR_HIGH: f32 = theme::CARD_ROW + 2.0 * theme::ROW_PAD;

    pub fn height(&self) -> f32 {
        match self {
            PrLine::Story { .. } => theme::STORY_HEAD,
            PrLine::Subtask { .. } => Self::SUBTASK_HIGH,
            PrLine::Pr { .. } => Self::PR_HIGH,
        }
    }

    fn level(&self) -> u8 {
        match self {
            PrLine::Story { .. } => 0,
            PrLine::Subtask { .. } => 1,
            PrLine::Pr { level, .. } => *level,
        }
    }

    fn is_head(&self) -> bool {
        !matches!(self, PrLine::Pr { .. })
    }

    fn kid(&self, rect: Rect) -> Kid {
        match self {
            PrLine::Subtask { holds_prs, .. } => Kid::sub(rect, self.level(), *holds_prs),
            PrLine::Story { .. } | PrLine::Pr { .. } => Kid::pr(rect, self.level()),
        }
    }
}

struct Placed<'a> {
    line: PrLine<'a>,
    key: IdSalt,
    top: f32,
}

struct ShownCards<'a> {
    by_key: HashMap<&'a str, &'a Card>,
    picked_repo: bool,
}

impl<'a> ShownCards<'a> {
    fn of<'k>(&'k self, keys: &'k [String]) -> impl Iterator<Item = &'a Card> + 'k {
        keys.iter()
            .filter_map(|key| self.by_key.get(key.as_str()).copied())
    }

    fn holds(&self, keys: &[String]) -> bool {
        self.of(keys).next().is_some()
    }

    fn leaves_out(&self, group: &Group) -> bool {
        self.picked_repo
            && !self.holds(&group.cards)
            && !group.subs.iter().any(|sub| self.holds(&sub.cards))
    }
}

#[derive(Default)]
pub struct PrLines<'a> {
    placed: Vec<Placed<'a>>,
    high: f32,
}

impl<'a> PrLines<'a> {
    pub fn of(band: &'a Band, repo: Option<&str>, folds: &Folds) -> Self {
        let mut lines = PrLines::default();
        let cards = band
            .cards
            .iter()
            .filter(|card| repo.is_none_or(|repo| card.repo == repo));
        if band.groups.is_empty() {
            for card in cards {
                lines.pr("", "", card, 0);
            }
            return lines;
        }
        let mut shown = ShownCards {
            by_key: HashMap::with_capacity(band.cards.len()),
            picked_repo: repo.is_some(),
        };
        for card in cards {
            shown.by_key.entry(card.key.as_str()).or_insert(card);
        }
        for group in &band.groups {
            if !shown.leaves_out(group) {
                lines.group(group, &shown, folds);
            }
        }
        lines
    }

    fn group(&mut self, group: &'a Group, shown: &ShownCards<'a>, folds: &Folds) {
        let own = shown.of(&group.cards);
        if !group.fold {
            own.for_each(|card| self.pr(&group.key, "", card, 0));
            return;
        }
        let open = folds.open(&Folds::group(&group.key), true);
        let key = IdSalt::new(("story", &group.key));
        self.push(key, PrLine::Story { group, open });
        if !open {
            return;
        }
        own.for_each(|card| self.pr(&group.key, "", card, 1));
        for sub in &group.subs {
            let holds_prs = shown.holds(&sub.cards);
            if shown.picked_repo && !holds_prs {
                continue;
            }
            let open = folds.open(&Folds::group(&sub.key), true);
            let key = IdSalt::new(("subtask", &group.key, &sub.key));
            self.push(
                key,
                PrLine::Subtask {
                    sub,
                    open,
                    holds_prs,
                },
            );
            if open {
                shown
                    .of(&sub.cards)
                    .for_each(|card| self.pr(&group.key, &sub.key, card, 2));
            }
        }
    }

    fn pr(&mut self, group: &str, sub: &str, card: &'a Card, level: u8) {
        let key = IdSalt::new(("pr", group, sub, &card.key));
        self.push(key, PrLine::Pr { card, level });
    }

    fn push(&mut self, key: IdSalt, line: PrLine<'a>) {
        let top = self.high;
        self.high += line.height();
        self.placed.push(Placed { line, key, top });
    }

    pub fn count(&self) -> usize {
        self.placed.len()
    }

    pub fn pr_count(&self) -> usize {
        self.placed
            .iter()
            .filter(|placed| matches!(placed.line, PrLine::Pr { .. }))
            .count()
    }

    pub fn key(&self, at: usize) -> IdSalt {
        self.placed[at].key
    }

    pub fn line(&self, at: usize) -> PrLine<'a> {
        self.placed[at].line
    }

    pub fn paint_branches(&self, ui: &Ui, origin: Pos2) {
        let view = ui.clip_rect().y_range();
        for (at, head) in self.placed.iter().enumerate() {
            if head.line.is_head() {
                Self::paint_branch(ui, origin, view, head, &self.placed[at + 1..]);
            }
        }
    }

    fn paint_branch(ui: &Ui, origin: Pos2, view: Rangef, head: &Placed, below: &[Placed]) {
        let level = head.line.level();
        let kids = below
            .iter()
            .take_while(|placed| placed.line.level() > level)
            .filter(|placed| placed.line.level() == level + 1);
        let Some(last) = kids.clone().last() else {
            return;
        };
        let rect = |placed: &Placed| {
            Rect::from_min_size(
                origin + vec2(theme::NO_GAP, placed.top),
                vec2(ui.available_width(), placed.line.height()),
            )
        };
        let (head, end) = (rect(head), rect(last));
        if !Rangef::new(head.top(), end.bottom()).intersects(view) {
            return;
        }
        let kids: Vec<Kid> = kids
            .filter(|placed| std::ptr::eq(*placed, last) || rect(placed).y_range().intersects(view))
            .map(|placed| placed.line.kid(rect(placed)))
            .collect();
        Branch::from_head(head.left(), head.center().y, level, &kids).paint(ui);
    }
}
