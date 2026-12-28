use crate::uninstall::{Question, Removed, UninstallState};
use eframe::egui::{Context, Id, RichText, Ui};
use prw_answers::uninstall::AppFate;
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{self, Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;

const GITHUB_STAYS: &str =
    "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.";
const YOUR_FILES_STAY: &str = "Your ticket notes and review records stay.";

struct Words {
    question: &'static str,
    after: &'static str,
    changes: &'static [&'static str],
    keep: &'static str,
    done: &'static str,
    nothing_left: &'static str,
}

const APP_GOES: Words = Words {
    question: "Uninstall PR Watch?",
    after: "Nothing of it keeps running. A reinstall brings it back; your settings are gone for good if Keep my settings is unticked.",
    changes: &[
        "The watcher, the review sessions and the dashboard stop.",
        "The watcher, the skill links, the session hook and the login item are removed.",
        GITHUB_STAYS,
        YOUR_FILES_STAY,
    ],
    keep: "Your settings, your own team presets, review marks, logs and saved tokens stay, so a reinstall picks up where it left off. Unticked: those go too.",
    done: "PR Watch is uninstalled",
    nothing_left: "Nothing of PR Watch is left running.",
};

const APP_STAYS: Words = Words {
    question: "Uninstall this copy of PR Watch?",
    after: "Nothing of this copy keeps running. Its settings are gone for good if Keep my settings is unticked.",
    changes: &[
        "The watcher, the review sessions and the dashboard of this copy stop.",
        "The skill links of this copy are removed.",
        "The app, its login item, the session hook, the permission rule and the saved GitHub and Jira logins stay: the PR Watch in ~/.pr-watch uses them too.",
        GITHUB_STAYS,
        YOUR_FILES_STAY,
    ],
    keep: "Your settings, your own team presets, review marks and logs stay. Unticked: those go too. The logins in your password store stay either way.",
    done: "This copy of PR Watch is uninstalled",
    nothing_left: "Nothing of this copy is left running.",
};

const APP_GOES_OTHER: Words = Words {
    question: "Uninstall PR Watch?",
    after: "Nothing of it keeps running. A reinstall brings it back; your settings are gone for good if Keep my settings is unticked.",
    changes: &[
        "The watcher, the review sessions and the dashboard stop.",
        "The watcher, the skill links and the session hook are removed.",
        GITHUB_STAYS,
        YOUR_FILES_STAY,
    ],
    keep: "Your settings, your own team presets, review marks, logs and saved tokens stay, so a reinstall picks up where it left off. Unticked: those go too.",
    done: "PR Watch is uninstalled",
    nothing_left: "Nothing of PR Watch is left running.",
};

const APP_STAYS_OTHER: Words = Words {
    question: "Uninstall this copy of PR Watch?",
    after: "Nothing of this copy keeps running. Its settings are gone for good if Keep my settings is unticked.",
    changes: &[
        "The watcher, the review sessions and the dashboard of this copy stop.",
        "The skill links of this copy are removed.",
        "The app, the session hook, the permission rule and the saved GitHub and Jira logins stay: the PR Watch in ~/.pr-watch uses them too.",
        GITHUB_STAYS,
        YOUR_FILES_STAY,
    ],
    keep: "Your settings, your own team presets, review marks and logs stay. Unticked: those go too. The logins in your password store stay either way.",
    done: "This copy of PR Watch is uninstalled",
    nothing_left: "Nothing of this copy is left running.",
};

impl Words {
    fn of(app: AppFate) -> &'static Words {
        Self::of_for(app, prw_types::System::current())
    }

    fn of_for(app: AppFate, system: prw_types::System) -> &'static Words {
        match (app, system) {
            (AppFate::Goes, prw_types::System::Mac) => &APP_GOES,
            (AppFate::Stays, prw_types::System::Mac) => &APP_STAYS,
            (AppFate::Goes, _) => &APP_GOES_OTHER,
            (AppFate::Stays, _) => &APP_STAYS_OTHER,
        }
    }
}

const UNFINISHED: &str = "Uninstall did not finish";

#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    Close,
    Yes(bool),
}

pub struct UninstallDialog;

impl UninstallDialog {
    pub fn changes_for(app: AppFate, system: prw_types::System) -> &'static [&'static str] {
        Words::of_for(app, system).changes
    }

    pub fn show(ctx: &Context, state: &mut UninstallState) -> Option<bool> {
        if state.question == Question::Closed {
            return None;
        }
        let words = Words::of(state.app);
        let modal = Dialog::modal(ctx, Id::unique("prw-uninstall")).show(ctx, |ui| {
            ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
            match &mut state.question {
                Question::Asking { keep } => Self::asking(ui, words, keep),
                Question::Running => {
                    ui.label(RichText::new("Uninstalling\u{2026}").font(semibold(theme::HEADING)));
                    Answer::Waiting
                }
                Question::Done(removed) => Self::done(ui, removed),
                Question::Refused(why) => Self::refused(ui, why),
                Question::Closed => Answer::Waiting,
            }
        });
        let running = matches!(state.question, Question::Running);
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() && !running => Answer::Close,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::Close => {
                state.close();
                None
            }
            Answer::Yes(keep) => Some(keep),
        }
    }

    fn asking(ui: &mut Ui, words: &Words, keep: &mut bool) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(words.question).font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(words.after).color(t.muted));
        ui.add_space(theme::ROW_GAP);
        for line in words.changes {
            ui.label(RichText::new(*line).color(t.muted));
        }
        ui.add_space(theme::ROW_GAP);
        let keep_box = controls::checkbox(ui, keep, "Keep my settings");
        widgets::tooltip(keep_box, words.keep);
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel")),
            presses: &[Press::danger("Uninstall")],
            first: dialogfoot::newly_shown(ui, "uninstall"),
        };
        match foot.show(ui) {
            Pressed::Press(_) => Answer::Yes(*keep),
            Pressed::Cancel => Answer::Close,
            Pressed::Waiting => Answer::Waiting,
        }
    }

    fn done(ui: &mut Ui, removed: &Removed) -> Answer {
        let t = theme::tokens(ui.ctx());
        let words = Words::of(removed.app);
        let title = if removed.unfinished() {
            UNFINISHED
        } else {
            words.done
        };
        ui.label(RichText::new(title).font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        for line in &removed.lines {
            ui.label(RichText::new(line).color(t.text));
        }
        if removed.unfinished() {
            ui.label(RichText::new("Still running:").color(t.red));
            for line in &removed.left {
                ui.label(RichText::new(line).color(t.red));
            }
        } else {
            ui.label(RichText::new(words.nothing_left).color(t.muted));
        }
        Self::close(ui)
    }

    fn refused(ui: &mut Ui, why: &str) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(UNFINISHED).font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(why).color(t.text));
        Self::close(ui)
    }

    fn close(ui: &mut Ui) -> Answer {
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Close")),
            presses: &[],
            first: false,
        };
        match foot.show(ui) {
            Pressed::Waiting => Answer::Waiting,
            Pressed::Cancel | Pressed::Press(_) => Answer::Close,
        }
    }
}
