use crate::toolparts;
use eframe::egui::{AsIdSalt, Color32, RichText, Stroke, Ui};
use egui_extras::Size;
use prw_ui::tables::TableParts;
use prw_ui::theme;

const LINE_HIGH: f32 = theme::CONTROL_HIGH + theme::ROW_GAP;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SwitchColumn {
    Approval,
    Conflicts,
    Checks,
}

impl SwitchColumn {
    pub fn at(self) -> usize {
        match self {
            Self::Approval => 0,
            Self::Conflicts => 1,
            Self::Checks => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuleCell {
    Repo,
    Author,
    AutoReview,
    Review,
    Switch(SwitchColumn),
    Tag,
    From,
    Order,
    Remove,
}

impl RuleCell {
    fn head(self) -> &'static str {
        match self {
            Self::Repo => "Repo",
            Self::Author => "Author",
            Self::AutoReview => "Auto review",
            Self::Review => "Review",
            Self::Switch(SwitchColumn::Approval) => "Approval",
            Self::Switch(SwitchColumn::Conflicts) => "Conflicts",
            Self::Switch(SwitchColumn::Checks) => "Checks",
            Self::From => "From",
            Self::Order => "Order",
            Self::Tag | Self::Remove => "",
        }
    }

    pub fn inset(self) -> f32 {
        match self {
            Self::Repo | Self::Order => theme::PAD,
            Self::Author | Self::AutoReview | Self::Review | Self::Switch(_) | Self::From => {
                theme::ROW_GAP
            }
            Self::Tag | Self::Remove => theme::NO_GAP,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuleTableKind {
    Rules,
    BuiltIn,
    Everyone,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowShape {
    OneLine,
    TwoLines,
}

pub struct RuleColumns {
    shape: RowShape,
    repo: f32,
    review: f32,
    switches: [f32; 3],
    gap: f32,
}

impl RuleColumns {
    pub fn of<'a>(
        ui: &Ui,
        repo: f32,
        levels: impl Iterator<Item = &'a str>,
        switches: impl Iterator<Item = &'a str>,
    ) -> Self {
        let level = Self::pick_width(ui, levels);
        let switch = Self::pick_width(ui, switches);
        let one_line = RuleColumns {
            shape: RowShape::OneLine,
            repo: repo.max(theme::RULE_COL_REPO),
            review: level.max(theme::RULE_COL_REVIEW),
            switches: [
                switch.max(theme::RULE_COL_APPROVAL),
                switch.max(theme::RULE_COL_CONFLICTS),
                switch.max(theme::RULE_COL_CHECKS),
            ],
            gap: ui.spacing().item_spacing.x,
        };
        if ui.available_width() >= one_line.least() {
            one_line
        } else {
            RuleColumns {
                shape: RowShape::TwoLines,
                ..one_line
            }
        }
    }

    fn pick_width<'a>(ui: &Ui, faces: impl Iterator<Item = &'a str>) -> f32 {
        let mut spacing = ui.spacing().clone();
        spacing.button_padding.x = theme::ROW_GAP;
        toolparts::pick_width(ui.ctx(), &spacing, faces)
    }

    fn least(&self) -> f32 {
        let lines = self.table(RuleTableKind::Rules).lines;
        let line = |slots: &Vec<Slot>| self.across(slots.iter().map(|slot| slot.size));
        lines.iter().map(line).fold(theme::NO_GAP, f32::max)
    }

    fn across(&self, sizes: impl Iterator<Item = Size>) -> f32 {
        sizes.map(|size| size.range().min + self.gap).sum::<f32>() - self.gap
    }

    fn size(&self, cell: RuleCell) -> Size {
        match cell {
            RuleCell::Repo => Size::exact(self.repo),
            RuleCell::Author | RuleCell::AutoReview => Size::exact(theme::RULE_COL_AUTHOR),
            RuleCell::Switch(switch) => Size::exact(self.switches[switch.at()]),
            RuleCell::Review if self.shape == RowShape::OneLine => {
                Size::remainder().at_least(self.review)
            }
            RuleCell::Tag if self.shape == RowShape::OneLine => Size::exact(theme::RULE_COL_TAG),
            RuleCell::Review | RuleCell::Tag | RuleCell::From => Size::remainder(),
            RuleCell::Order => Size::exact(theme::RULE_COL_ORDER),
            RuleCell::Remove => Size::exact(theme::RULE_COL_DROP),
        }
    }

    pub fn table(&self, kind: RuleTableKind) -> RuleLines {
        use RuleCell::{Author, AutoReview, From, Order, Remove, Repo, Review, Switch, Tag};
        let own = |cell| Slot {
            cell: Some(cell),
            size: self.size(cell),
        };
        let over = |cell, covered: &[RuleCell]| Slot {
            cell,
            size: Size::exact(self.across(covered.iter().map(|&cell| self.size(cell)))),
        };
        let approval = Switch(SwitchColumn::Approval);
        let conflicts = Switch(SwitchColumn::Conflicts);
        let checks = Switch(SwitchColumn::Checks);
        let lines = match (self.shape, kind) {
            (RowShape::OneLine, RuleTableKind::Rules) => vec![vec![
                own(Repo),
                own(Author),
                own(Review),
                own(approval),
                own(conflicts),
                own(checks),
                own(Tag),
                own(Order),
                own(Remove),
            ]],
            (RowShape::OneLine, RuleTableKind::BuiltIn) => vec![vec![
                own(Repo),
                own(AutoReview),
                own(Review),
                over(
                    Some(From),
                    &[approval, conflicts, checks, Tag, Order, Remove],
                ),
            ]],
            (RowShape::OneLine, RuleTableKind::Everyone) => vec![vec![
                own(Repo),
                own(Author),
                own(Review),
                own(approval),
                own(conflicts),
                own(checks),
                over(Some(From), &[Tag, Order, Remove]),
            ]],
            (RowShape::TwoLines, RuleTableKind::Rules) => vec![
                vec![own(Repo), own(Author), own(Review), own(Order), own(Remove)],
                vec![
                    over(None, &[Repo]),
                    own(approval),
                    own(conflicts),
                    own(checks),
                    own(Tag),
                ],
            ],
            (RowShape::TwoLines, RuleTableKind::BuiltIn) => vec![vec![
                own(Repo),
                own(AutoReview),
                own(Review),
                over(Some(From), &[Order, Remove]),
            ]],
            (RowShape::TwoLines, RuleTableKind::Everyone) => vec![
                vec![
                    own(Repo),
                    own(Author),
                    own(Review),
                    over(None, &[Order, Remove]),
                ],
                vec![
                    over(None, &[Repo]),
                    own(approval),
                    own(conflicts),
                    own(checks),
                    own(From),
                ],
            ],
        };
        RuleLines { lines }
    }
}

#[derive(Clone, Copy)]
struct Slot {
    cell: Option<RuleCell>,
    size: Size,
}

pub struct RuleLines {
    lines: Vec<Vec<Slot>>,
}

impl RuleLines {
    pub fn show<R>(
        &self,
        ui: &mut Ui,
        key: impl AsIdSalt,
        rows: impl FnOnce(&mut Ui, &Self) -> R,
    ) -> R {
        let t = theme::tokens(ui.ctx());
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            ui.spacing_mut().button_padding.x = theme::ROW_GAP;
            self.draw(ui, key, TableParts::HEAD_HIGH, None, |ui, cell| {
                ui.add_space(cell.inset());
                ui.label(
                    RichText::new(cell.head())
                        .font(theme::semibold(theme::SMALL))
                        .color(t.muted),
                );
            });
            Self::divide(ui);
            ui.add_space(theme::ROW_GAP);
            rows(ui, self)
        })
        .inner
    }

    pub fn row(
        &self,
        ui: &mut Ui,
        key: impl AsIdSalt,
        tint: Option<Color32>,
        add: impl FnMut(&mut Ui, RuleCell),
    ) {
        self.draw(ui, key, LINE_HIGH, tint, add);
    }

    pub fn divide(ui: &Ui) {
        let stroke = Stroke::new(theme::KIT_STROKE, theme::tokens(ui.ctx()).hair);
        let y = ui.cursor().top() - theme::KIT_STROKE / 2.0;
        ui.painter().hline(ui.max_rect().x_range(), y, stroke);
    }

    fn draw(
        &self,
        ui: &mut Ui,
        key: impl AsIdSalt,
        high: f32,
        tint: Option<Color32>,
        mut add: impl FnMut(&mut Ui, RuleCell),
    ) {
        ui.push_id(key, |ui| {
            for (at, slots) in self.lines.iter().enumerate() {
                let sizes: Vec<Size> = slots.iter().map(|slot| slot.size).collect();
                TableParts::row_strip(ui, at, high, &sizes, tint, |strip| {
                    for slot in slots {
                        match slot.cell {
                            Some(cell) => strip.cell(|ui| add(ui, cell)),
                            None => strip.empty(),
                        }
                    }
                });
            }
        });
    }
}
