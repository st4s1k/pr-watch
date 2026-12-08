use crate::cardouts::Outs;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::{null_default, Card};
use crate::prw::CardAction;
use eframe::egui::{
    self, accesskit::Role, Popup, PopupCloseBehavior, Response, RichText, Sense, TextWrapMode, Ui,
    WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;
use serde::Deserialize;

const TYPE_HERE: &str = "Type a login or a group";
const NAMED_AT_MOST: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Person {
    #[serde(deserialize_with = "null_default")]
    pub login: String,
    #[serde(deserialize_with = "null_default")]
    pub approved: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TakenOff {
    #[serde(deserialize_with = "null_default")]
    pub login: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Offer {
    #[serde(deserialize_with = "null_default")]
    pub group: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub own: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GroupChoice {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub new: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reviewers {
    #[serde(deserialize_with = "null_default")]
    pub people: Vec<Person>,
    #[serde(deserialize_with = "null_default")]
    pub asked_line: String,
    #[serde(deserialize_with = "null_default")]
    pub off: Vec<TakenOff>,
    pub default: Option<Offer>,
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<GroupChoice>,
}

impl Reviewers {
    fn asks(&self, new: &[String]) -> String {
        let who = if new.len() > NAMED_AT_MOST {
            format!("{} people", new.len())
        } else {
            new.join(", ")
        };
        let again = new
            .iter()
            .all(|login| self.off.iter().any(|off| off.login == *login));
        format!("asks {who}{}", if again { " again" } else { "" })
    }
}

fn ask(who: &str) -> MinePress {
    MinePress::Reviewers {
        add: vec![who.to_string()],
        remove: Vec::new(),
    }
}

fn take_off(who: &str) -> MinePress {
    MinePress::Reviewers {
        add: Vec::new(),
        remove: vec![who.to_string()],
    }
}

struct Line {
    pressed: Option<MinePress>,
    indent: f32,
    add: Response,
}

pub(crate) struct ReviewersRow<'a> {
    pub card: &'a Card,
    pub reviewers: &'a Reviewers,
}

impl ReviewersRow<'_> {
    fn action(&self, press: MinePress) -> CardAction {
        CardAction::Mine {
            key: self.card.key.clone(),
            repo: self.card.repo.clone(),
            number: self.card.number,
            press,
        }
    }

    pub(crate) fn show(&self, ui: &mut Ui, outs: &mut Outs) -> Option<CardAction> {
        let id = egui::Id::unique(("reviewers add", &self.card.key));
        let mut typed: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let any = self.action(take_off(""));
        let place = InPlace::of(outs.pending, &any);
        let mut pressed = None;
        ui.add_enabled_ui(!place.waits(), |ui| {
            let line = self.line(ui);
            pressed = self.under(ui, line.indent).or(line.pressed);
            Popup::menu(&line.add)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                    if let Some(press) = self.adder(ui, &mut typed) {
                        pressed = Some(press);
                        ui.close();
                    }
                });
        });
        place.draw(ui);
        place.reason(ui);
        if pressed.is_some() {
            typed.clear();
        }
        ui.data_mut(|data| data.insert_temp(id, typed));
        pressed.map(|press| self.action(press))
    }

    fn line(&self, ui: &mut Ui) -> Line {
        let t = theme::tokens(ui.ctx());
        let mut pressed = None;
        let row = ui.horizontal_wrapped(|ui| {
            let left = ui.cursor().left();
            ui.label(RichText::new("Reviewers").font(theme::semibold(theme::BODY)));
            let indent = ui.cursor().left() - left;
            if self.reviewers.people.is_empty() {
                ui.label(RichText::new("Nobody asked yet").color(t.amber));
                if let Some(offer) = &self.reviewers.default {
                    if widgets::link(ui, &format!("Ask {}", offer.group), false).clicked() {
                        pressed = Some(ask(&offer.group));
                    }
                }
            }
            for person in &self.reviewers.people {
                let login = &person.login;
                ui.label(login);
                if person.approved {
                    let (rect, tick) =
                        ui.allocate_exact_size(egui::Vec2::splat(theme::ICON), Sense::hover());
                    Icon::Check.paint(ui, rect, t.green);
                    tick.widget_info(|| {
                        WidgetInfo::labeled(Role::Label, true, format!("{login} approved"))
                    });
                } else if widgets::icon_button_tip(
                    ui,
                    Icon::Cross,
                    &format!("Take {login} off"),
                    &format!("GitHub stops asking {login}"),
                    false,
                )
                .clicked()
                {
                    pressed = Some(take_off(login));
                }
            }
            (indent, widgets::link(ui, "+ Add", false))
        });
        let (indent, add) = row.inner;
        Line {
            pressed,
            indent,
            add,
        }
    }

    fn under(&self, ui: &mut Ui, indent: f32) -> Option<MinePress> {
        let t = theme::tokens(ui.ctx());
        let reviewers = self.reviewers;
        let muted = |words: String| RichText::new(words).color(t.muted);
        let mut pressed = None;
        if let Some(offer) = &reviewers.default {
            let kind = if offer.own {
                "this repo's group"
            } else {
                "the default group"
            };
            let words = format!("{} is {kind} · {} people", offer.group, offer.count);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(indent);
                ui.label(muted(words));
            });
        }
        if reviewers.asked_line.is_empty() && reviewers.off.is_empty() {
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(indent);
            let mut after = !reviewers.asked_line.is_empty();
            if after {
                ui.label(muted(reviewers.asked_line.clone()));
            }
            for off in &reviewers.off {
                let dot = if after { "· " } else { "" };
                ui.label(muted(format!("{dot}{} taken off ·", off.login)));
                after = true;
                if widgets::link(ui, "Undo", false).clicked() {
                    pressed = Some(ask(&off.login));
                }
            }
        });
        pressed
    }

    fn adder(&self, ui: &mut Ui, typed: &mut String) -> Option<MinePress> {
        let t = theme::tokens(ui.ctx());
        let field = ui.add(
            egui::TextEdit::singleline(typed)
                .hint_text(TYPE_HERE)
                .desired_width(theme::KIT_FIELD_WIDTH),
        );
        field.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, TYPE_HERE));
        let wanted = typed.trim().trim_start_matches('@').to_string();
        let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let mut pressed = (enter && !wanted.is_empty()).then(|| ask(&wanted));
        let matches = |name: &str| name.to_lowercase().contains(&wanted.to_lowercase());
        for group in self
            .reviewers
            .groups
            .iter()
            .filter(|group| matches(&group.name))
        {
            let head = format!("{} · group of {}", group.name, group.count);
            if group.new.is_empty() {
                ui.label(RichText::new(format!("{head} · all asked")).color(t.faint));
                continue;
            }
            let words = format!("{head} · {}", self.reviewers.asks(&group.new));
            if widgets::link(ui, &words, false).clicked() {
                pressed = Some(ask(&group.name));
            }
        }
        for off in self.reviewers.off.iter().filter(|off| matches(&off.login)) {
            let words = format!("{} · taken off {} · asks again", off.login, off.at);
            if widgets::link(ui, &words, false).clicked() {
                pressed = Some(ask(&off.login));
            }
        }
        pressed
    }
}
