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
    pub facts: usize,
    pub facts_width: &'a dyn Fn(usize) -> f32,
    pub age: Option<KeptAge>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MyRowFit {
    pub kept_facts: usize,
    pub form: AgeForm,
    pub calls_room: f32,
    pub state_room: f32,
    pub show_spin: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptAge {
    pub long: f32,
    pub short: f32,
}

pub struct ReviewRowWidths {
    pub room: f32,
    pub dot: f32,
    pub repo: f32,
    pub link: f32,
    pub author: Option<f32>,
    pub own_age: Option<f32>,
    pub kept_age: Option<KeptAge>,
    pub blocker: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReviewRowFit {
    pub repo_room: f32,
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

    let fits = |kept: usize, age: Option<f32>| {
        let shown = [
            has_calls.then_some(w.calls),
            has_state.then_some(w.spin + w.state),
            has_link.then_some(w.link),
        ];
        let widths = shown
            .into_iter()
            .flatten()
            .chain((kept > 0).then(|| (w.facts_width)(kept)))
            .chain(age);
        widths.map(|width| width + w.dot).sum::<f32>() - w.dot <= w.room + 0.01
    };
    let whole = |kept_facts: usize, form: AgeForm| MyRowFit {
        kept_facts,
        form,
        calls_room: w.calls,
        state_room: w.state,
        show_spin: w.spin > 0.0,
    };

    let long_age = w.age.map(|age| age.long);
    if let Some(kept) = (0..=w.facts).rev().find(|kept| fits(*kept, long_age)) {
        return whole(kept, AgeForm::Long);
    }
    let short_age = w.age.map(|age| age.short);
    if fits(0, short_age) {
        return whole(0, AgeForm::Short);
    }

    let link_and_age: f32 = [has_link.then_some(w.link), short_age]
        .into_iter()
        .flatten()
        .map(|width| w.dot + width)
        .sum();
    let calls_and_spin = w.spin + if has_calls { w.calls + w.dot } else { 0.0 };
    if has_state && w.room >= link_and_age + calls_and_spin {
        return MyRowFit {
            state_room: (w.room - link_and_age - calls_and_spin).min(w.state),
            ..whole(0, AgeForm::Short)
        };
    }
    MyRowFit {
        calls_room: (w.room - link_and_age).clamp(0.0, w.calls),
        state_room: 0.0,
        show_spin: false,
        ..whole(0, AgeForm::Short)
    }
}

pub fn fit_review_row(w: &ReviewRowWidths) -> ReviewRowFit {
    let dotted = |part: Option<f32>| part.map_or(0.0, |wide| w.dot + wide);
    let kept = |form: AgeForm| {
        let age = w.kept_age.map(|age| match form {
            AgeForm::Long => age.long,
            AgeForm::Short => age.short,
        });
        w.link + dotted(age) + w.blocker
    };
    let (author, own_age) = (dotted(w.author), dotted(w.own_age));
    for (show_author, show_own_age, extra) in [
        (w.author.is_some(), w.own_age.is_some(), author + own_age),
        (w.author.is_some(), false, author),
        (false, false, 0.0),
    ] {
        if w.repo + extra + kept(AgeForm::Long) <= w.room + 0.01 {
            return ReviewRowFit {
                repo_room: w.repo,
                show_author,
                show_own_age,
                form: AgeForm::Long,
            };
        }
    }
    ReviewRowFit {
        repo_room: (w.room - kept(AgeForm::Short)).clamp(0.0, w.repo),
        show_author: false,
        show_own_age: false,
        form: AgeForm::Short,
    }
}
