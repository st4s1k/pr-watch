use eframe::egui::{self, Rect, Sense, Ui};
pub use prw_answers::mineparts::LastRead;
use prw_ui::widgets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeForm {
    Long,
    Short,
}

pub struct HoverTarget<'a> {
    pub rect: Rect,
    pub words: &'a str,
    pub repo: &'a str,
    pub kind: &'a str,
    pub key: &'a str,
}

pub struct MyRowWidths<'a> {
    pub room: f32,
    pub dot: f32,
    pub calls: f32,
    pub state: f32,
    pub spin: f32,
    pub link: f32,
    pub parts: &'a [f32],
    pub long_age: f32,
    pub short_age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MyRowFit {
    pub kept_parts: usize,
    pub form: AgeForm,
    pub calls_room: f32,
    pub state_room: f32,
    pub show_spin: bool,
}

pub struct ReviewRowWidths {
    pub room: f32,
    pub dot: f32,
    pub base: f32,
    pub author: Option<f32>,
    pub own_age: Option<f32>,
    pub long_age: f32,
    pub short_age: f32,
    pub blocker: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewRowFit {
    pub show_author: bool,
    pub show_own_age: bool,
    pub form: AgeForm,
}

pub trait LastReadUi {
    fn active(&self) -> bool;
    fn long(&self) -> String;
    fn short(&self) -> String;
    fn text(&self, form: AgeForm) -> String;
    fn tip(&self, repo: &str) -> String;
    fn paint_hover(&self, ui: &mut Ui, target: &HoverTarget<'_>);
}

impl LastReadUi for LastRead {
    fn active(&self) -> bool {
        !self.age.is_empty()
    }

    fn long(&self) -> String {
        format!("read {} ago", self.age)
    }

    fn short(&self) -> String {
        format!("{} old", self.age)
    }

    fn text(&self, form: AgeForm) -> String {
        match form {
            AgeForm::Long => self.long(),
            AgeForm::Short => self.short(),
        }
    }

    fn tip(&self, repo: &str) -> String {
        if self.when.is_empty() {
            return String::new();
        }
        let short = repo
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("This repo");
        format!(
            "{short} was last read at {}. PR Watch reads it again at the next check.",
            self.when
        )
    }

    fn paint_hover(&self, ui: &mut Ui, target: &HoverTarget<'_>) {
        let resp = ui.interact(
            target.rect,
            ui.scope_id().with((target.kind, target.key)),
            Sense::hover(),
        );
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), target.words)
        });
        widgets::tooltip(resp, &self.tip(target.repo));
    }
}

pub fn fit_my_row(w: &MyRowWidths<'_>) -> MyRowFit {
    let has_calls = w.calls > 0.0;
    let has_state = w.state > 0.0 || w.spin > 0.0;
    let has_link = w.link > 0.0;

    let width_of = |kept: usize, age_w: f32, state_w: f32| -> f32 {
        let mut total = 0.0_f32;
        let mut any = false;
        let mut push = |part: f32| {
            if any {
                total += w.dot;
            }
            total += part;
            any = true;
        };
        if has_calls {
            push(w.calls);
        }
        if has_state {
            push(w.spin + state_w);
        }
        if has_link {
            push(w.link);
        }
        for part in w.parts.iter().take(kept) {
            push(*part);
        }
        push(age_w);
        total
    };

    for kept in (0..=w.parts.len()).rev() {
        if width_of(kept, w.long_age, w.state) <= w.room + 0.01 {
            return MyRowFit {
                kept_parts: kept,
                form: AgeForm::Long,
                calls_room: w.calls,
                state_room: w.state,
                show_spin: w.spin > 0.0,
            };
        }
    }
    if width_of(0, w.short_age, w.state) <= w.room + 0.01 {
        return MyRowFit {
            kept_parts: 0,
            form: AgeForm::Short,
            calls_room: w.calls,
            state_room: w.state,
            show_spin: w.spin > 0.0,
        };
    }

    let mandatory = if has_link {
        w.link + w.dot + w.short_age
    } else {
        w.short_age
    };
    let fixed_with_calls_and_spin = mandatory
        + if has_calls { w.calls + w.dot } else { 0.0 }
        + if has_state { w.spin + w.dot } else { 0.0 };
    if has_state && w.room >= fixed_with_calls_and_spin {
        return MyRowFit {
            kept_parts: 0,
            form: AgeForm::Short,
            calls_room: w.calls,
            state_room: (w.room - fixed_with_calls_and_spin).min(w.state),
            show_spin: w.spin > 0.0,
        };
    }
    let calls_room = if has_calls {
        (w.room - mandatory - w.dot).max(0.0).min(w.calls)
    } else {
        0.0
    };
    MyRowFit {
        kept_parts: 0,
        form: AgeForm::Short,
        calls_room,
        state_room: 0.0,
        show_spin: false,
    }
}

pub fn fit_review_row(w: &ReviewRowWidths) -> ReviewRowFit {
    let fits = |show_author: bool, show_own_age: bool, age_w: f32| -> bool {
        let mut total = w.base;
        if show_author {
            if let Some(author) = w.author {
                total += w.dot + author;
            }
        }
        if show_own_age {
            if let Some(own) = w.own_age {
                total += w.dot + own;
            }
        }
        total += w.dot + age_w + w.blocker;
        total <= w.room + 0.01
    };

    let has_author = w.author.is_some();
    let has_own = w.own_age.is_some();
    for (show_author, show_own_age, form, age_w) in [
        (has_author, has_own, AgeForm::Long, w.long_age),
        (has_author, false, AgeForm::Long, w.long_age),
        (false, false, AgeForm::Long, w.long_age),
    ] {
        if fits(show_author, show_own_age, age_w) {
            return ReviewRowFit {
                show_author,
                show_own_age,
                form,
            };
        }
    }
    ReviewRowFit {
        show_author: false,
        show_own_age: false,
        form: AgeForm::Short,
    }
}
