use super::painted::{Draw, Painted};
use super::stages::Stages;
use eframe::egui::{self, Color32, FullOutput, Pos2, Rect, RichText, Role, Shape};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::kit::{Catalog, Fixture, StateEntry};
use prw_ui::theme;
use prw_ui::themes::Scheme;

pub struct AccessNode {
    pub role: Role,
    pub rect: Rect,
    pub enabled: bool,
    pub label: String,
}

pub fn nodes_of<S>(harness: &Harness<'static, S>) -> Vec<AccessNode> {
    harness
        .query_all(By::new().recursive(true))
        .filter_map(|node| {
            let ak = node.accesskit_node();
            ak.bounding_box()?;
            Some(AccessNode {
                role: ak.role(),
                rect: node.rect(),
                enabled: !ak.is_disabled(),
                label: ak.label().unwrap_or_default(),
            })
        })
        .collect()
}

struct Ground {
    rect: Rect,
    colour: Color32,
}

struct PaintedBox {
    rect: Rect,
    outer_bg: Color32,
    eff_fill: Color32,
    stroke_width: f32,
    stroke_colour: Color32,
}

struct Violation {
    theme: &'static str,
    component: &'static str,
    state: &'static str,
    kind: &'static str,
    fg: Color32,
    bg: Color32,
    ratio: f32,
    min: f32,
    detail: String,
}

struct Allowance {
    component: &'static str,
    state: &'static str,
    kind: &'static str,
    except: &'static [&'static str],
    reason: &'static str,
}

const ALLOWED_LOW: &[Allowance] = &[
    Allowance {
        component: "*",
        state: "Disabled",
        kind: "*",
        except: READABLE_WHEN_DISABLED,
        reason: "Disabled controls and labels render dimmed intentionally",
    },
    Allowance {
        component: "*",
        state: "*",
        kind: "danger edge",
        except: &[],
        reason: "The danger press wears Power's soft red edge; its red words mark it",
    },
    Allowance {
        component: "chat-tab",
        state: "Error",
        kind: "circle-fill",
        except: &[],
        reason: "Ended chat tab dot renders soft in guide colour intentionally",
    },
];

const READABLE_WHEN_DISABLED: &[&str] = &["main-button", "chip", "switch", "board-switch", "link"];

const BOX_BUTTON_COMPONENTS: &[&str] = &[
    "chip",
    "main-button",
    "plain-button",
    "box-button",
    "question",
    "widget-buttons",
    "widget-dialog",
    "widget-switch",
    "widget-jira-comment",
    "widget-draft-row",
];

struct FrameReport {
    failures: Vec<Violation>,
    used_allowances: Vec<usize>,
    matched_box_buttons: Vec<usize>,
}

fn hex_str(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn bg_at(grounds: &[Ground], pos: Pos2) -> Color32 {
    for ground in grounds.iter().rev() {
        if ground.rect.contains(pos) {
            return ground.colour;
        }
    }
    grounds.first().map_or(Color32::BLACK, |g| g.colour)
}

fn allowance_match(item: &Allowance, component: &str, state: &str, kind: &str) -> bool {
    (item.component == "*" || item.component == component)
        && !item.except.contains(&component)
        && (item.state == "*" || item.state == state)
        && (item.kind == "*" || item.kind == kind)
}

struct SolidCircle {
    center: Pos2,
    radius: f32,
}

struct CheckContext<'a> {
    theme: &'static str,
    component: &'static str,
    state: &'static str,
    danger_edge: Color32,
    scope: Rect,
    grounds: Vec<Ground>,
    boxes: Vec<PaintedBox>,
    solid_circles: Vec<SolidCircle>,
    disabled_rects: Vec<Rect>,
    report: &'a mut FrameReport,
}

fn collect_solid_circles(
    shape: &Shape,
    xform: Option<egui::emath::TSTransform>,
    clip: Rect,
    out: &mut Vec<SolidCircle>,
) {
    match shape {
        Shape::Vec(items) => {
            for item in items {
                collect_solid_circles(item, xform, clip, out);
            }
        }
        Shape::Circle(circle) if circle.radius >= 2.0 && circle.fill.a() == 255 => {
            let center = xform.map_or(circle.center, |tf| tf * circle.center);
            if clip.contains(center) {
                out.push(SolidCircle {
                    center,
                    radius: circle.radius,
                });
            }
        }
        _ => {}
    }
}

impl CheckContext<'_> {
    fn record(
        &mut self,
        pos: Option<Pos2>,
        kind: &'static str,
        fg: Color32,
        bg: Color32,
        min: f32,
        detail: String,
    ) {
        let ratio = theme::contrast(fg, bg);
        if ratio + 0.005 >= min {
            return;
        }
        let state = if pos.is_some_and(|p| self.disabled_rects.iter().any(|r| r.contains(p))) {
            "Disabled"
        } else {
            self.state
        };
        if let Some((idx, _)) = ALLOWED_LOW
            .iter()
            .enumerate()
            .find(|(_, item)| allowance_match(item, self.component, state, kind))
        {
            if !self.report.used_allowances.contains(&idx) {
                self.report.used_allowances.push(idx);
            }
            return;
        }
        self.report.failures.push(Violation {
            theme: self.theme,
            component: self.component,
            state,
            kind,
            fg,
            bg,
            ratio,
            min,
            detail,
        });
    }

    fn walk_shape(&mut self, shape: &Shape, xform: Option<egui::emath::TSTransform>, clip: Rect) {
        let map_rect = |r: Rect| xform.map_or(r, |tf| tf.mul_rect(r));
        let map_pos = |p: Pos2| xform.map_or(p, |tf| tf * p);
        match shape {
            Shape::Vec(items) => {
                for item in items {
                    self.walk_shape(item, xform, clip);
                }
            }
            Shape::Rect(rect_shape) => {
                let clipped = map_rect(rect_shape.rect).intersect(clip);
                if clipped.size().any_nan() || !clipped.is_positive() {
                    return;
                }
                let outer = bg_at(&self.grounds, clipped.center());
                let eff_fill = if rect_shape.fill == Color32::TRANSPARENT {
                    outer
                } else {
                    let over = theme::over(rect_shape.fill, outer);
                    self.grounds.push(Ground {
                        rect: clipped,
                        colour: over,
                    });
                    over
                };
                self.boxes.push(PaintedBox {
                    rect: clipped,
                    outer_bg: outer,
                    eff_fill,
                    stroke_width: rect_shape.stroke.width,
                    stroke_colour: rect_shape.stroke.color,
                });
            }
            Shape::Circle(circle) => {
                if circle.radius < 2.0 {
                    return;
                }
                let center = map_pos(circle.center);
                if !self.scope.contains(center) || !clip.contains(center) {
                    return;
                }
                let bg = bg_at(&self.grounds, center);
                let halo_under_dot = circle.fill.a() < 255
                    && self.solid_circles.iter().any(|dot| {
                        dot.center.distance(center) <= 1.0 && dot.radius <= circle.radius
                    });
                if circle.fill != Color32::TRANSPARENT && !halo_under_dot {
                    let fg = theme::over(circle.fill, bg);
                    self.record(
                        Some(center),
                        "circle-fill",
                        fg,
                        bg,
                        3.0,
                        "circle fill".to_owned(),
                    );
                }
                if circle.stroke.width > 0.0 && circle.stroke.color != Color32::TRANSPARENT {
                    let fg = theme::over(circle.stroke.color, bg);
                    self.record(
                        Some(center),
                        "circle-stroke",
                        fg,
                        bg,
                        3.0,
                        "circle stroke".to_owned(),
                    );
                }
            }
            Shape::Text(text) => {
                let rect = map_rect(text.visual_bounding_rect());
                if !self.scope.contains(rect.center()) || !clip.contains(rect.center()) {
                    return;
                }
                let full = text.galley.text();
                if full.trim().is_empty() {
                    return;
                }
                let base_bg = bg_at(&self.grounds, rect.center());
                for sec in &text.galley.job.sections {
                    let slice = full
                        .get(sec.byte_range.start.0..sec.byte_range.end.0)
                        .unwrap_or("");
                    if slice.trim().is_empty() {
                        continue;
                    }
                    let raw_fg = if let Some(over) = text.override_text_color {
                        over
                    } else if sec.format.color != Color32::PLACEHOLDER {
                        sec.format.color
                    } else {
                        text.fallback_color
                    };
                    let raw_fg = raw_fg.gamma_multiply(text.opacity_factor);
                    if raw_fg == Color32::TRANSPARENT {
                        continue;
                    }
                    let sec_bg = if sec.format.background == Color32::TRANSPARENT {
                        base_bg
                    } else {
                        theme::over(
                            sec.format.background.gamma_multiply(text.opacity_factor),
                            base_bg,
                        )
                    };
                    let eff_fg = theme::over(raw_fg, sec_bg);
                    self.record(
                        Some(rect.center()),
                        "text",
                        eff_fg,
                        sec_bg,
                        4.5,
                        format!("text {:?}", slice.chars().take(24).collect::<String>()),
                    );
                }
            }
            _ => {}
        }
    }

    fn check_controls(&mut self, nodes: &[AccessNode]) {
        for node in nodes {
            let waived = !node.enabled && !READABLE_WHEN_DISABLED.contains(&self.component);
            if waived || !self.scope.contains(node.rect.center()) {
                continue;
            }
            let boxed_button = if node.role == Role::Button {
                if let Some(idx) = BOX_BUTTON_COMPONENTS
                    .iter()
                    .position(|id| *id == self.component)
                {
                    if !self.report.matched_box_buttons.contains(&idx) {
                        self.report.matched_box_buttons.push(idx);
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if !matches!(node.role, Role::Switch | Role::CheckBox | Role::TextInput)
                && !boxed_button
            {
                continue;
            }
            let mut best = 0.0_f32;
            let mut best_fg = self.grounds[0].colour;
            let mut best_bg = self.grounds[0].colour;
            for item in &self.boxes {
                let hits_node = item.rect.contains(node.rect.center())
                    || (node.role == Role::CheckBox && node.rect.contains(item.rect.center()));
                if !hits_node
                    || item.rect.width() > node.rect.width() + 12.0
                    || item.rect.height() > node.rect.height() + 12.0
                    || item.rect.height() < 10.0
                {
                    continue;
                }
                let fill_ratio = theme::contrast(item.eff_fill, item.outer_bg);
                if fill_ratio > best {
                    best = fill_ratio;
                    best_fg = item.eff_fill;
                    best_bg = item.outer_bg;
                }
                if item.stroke_width > 0.0 && item.stroke_colour != Color32::TRANSPARENT {
                    let eff_stroke = theme::over(item.stroke_colour, item.outer_bg);
                    let stroke_ratio = theme::contrast(eff_stroke, item.outer_bg);
                    if stroke_ratio > best {
                        best = stroke_ratio;
                        best_fg = eff_stroke;
                        best_bg = item.outer_bg;
                    }
                }
            }
            if best < 3.0 {
                let kind = if best_fg == theme::over(self.danger_edge, best_bg) {
                    "danger edge"
                } else {
                    "control"
                };
                self.record(
                    Some(node.rect.center()),
                    kind,
                    best_fg,
                    best_bg,
                    3.0,
                    format!("{:?} `{}`", node.role, node.label),
                );
            }
        }
    }
}

fn evaluate(
    scheme: &Scheme,
    component: &'static str,
    state: &'static str,
    scope: Rect,
    output: &FullOutput,
    nodes: &[AccessNode],
    report: &mut FrameReport,
) {
    let mut solid_circles = Vec::new();
    for clipped in &output.shapes {
        let tf = clipped.transform_after_tessellation;
        let xform = (tf != egui::emath::TSTransform::IDENTITY).then_some(tf);
        collect_solid_circles(&clipped.shape, xform, clipped.clip_rect, &mut solid_circles);
    }
    let disabled_rects: Vec<Rect> = nodes
        .iter()
        .filter(|n| !n.enabled)
        .map(|n| n.rect)
        .collect();
    let mut check = CheckContext {
        theme: scheme.name,
        danger_edge: scheme.palette.red_edge,
        component,
        state,
        scope,
        grounds: vec![Ground {
            rect: scope,
            colour: scheme.palette.bg,
        }],
        boxes: Vec::new(),
        solid_circles,
        disabled_rects,
        report,
    };
    for clipped in &output.shapes {
        let tf = clipped.transform_after_tessellation;
        let xform = (tf != egui::emath::TSTransform::IDENTITY).then_some(tf);
        check.walk_shape(&clipped.shape, xform, clipped.clip_rect);
    }
    check.check_controls(nodes);
}

pub fn check_all_sheets() {
    let catalog = Catalog::toolkit();
    let mut painters: Vec<Painted> = Scheme::ALL.iter().map(Painted::new).collect();
    let mut report = FrameReport {
        failures: Vec::new(),
        used_allowances: Vec::new(),
        matched_box_buttons: Vec::new(),
    };

    for part in catalog.parts() {
        let id = part.id();
        let fixture = Fixture::from_settings(&part.settings());
        for (state, entry) in part.states().entries() {
            if entry != StateEntry::Shown {
                continue;
            }
            for painted in &mut painters {
                let scheme = painted.scheme;
                let mut draw_fix = fixture.clone();
                let res = painted.inspect(
                    Draw(Box::new(move |ui| {
                        let cat = Catalog::toolkit();
                        let part_ref = cat.by_id(id).expect("part exists");
                        let t = theme::tokens(ui.ctx());
                        ui.label(RichText::new(state.title()).color(t.faint));
                        Catalog::draw_state(part_ref, ui, state, &mut draw_fix);
                    })),
                    |_ctx, output, scope, nodes| {
                        evaluate(scheme, id, state.title(), scope, output, nodes, &mut report);
                    },
                );
                res.unwrap_or_else(|err| panic!("inspect {id} in {}: {err}", scheme.name));
            }
        }
    }

    let mut unused = Vec::new();
    for (idx, allowance) in ALLOWED_LOW.iter().enumerate() {
        if !report.used_allowances.contains(&idx) {
            unused.push(format!(
                "{} / {} / {} ({})",
                allowance.component, allowance.state, allowance.kind, allowance.reason
            ));
        }
    }
    assert!(
        unused.is_empty(),
        "unused ALLOWED_LOW entries:\n{}",
        unused.join("\n")
    );
    let unmatched_buttons: Vec<&str> = BOX_BUTTON_COMPONENTS
        .iter()
        .enumerate()
        .filter_map(|(idx, id)| (!report.matched_box_buttons.contains(&idx)).then_some(*id))
        .collect();
    assert!(
        unmatched_buttons.is_empty(),
        "unmatched BOX_BUTTON_COMPONENTS entries: {unmatched_buttons:?}"
    );

    if !report.failures.is_empty() {
        let lines = format_failures(&report.failures);
        panic!("contrast guard failures:\n{}", lines.join("\n"));
    }
}

pub fn check_stage(name: &str) {
    let stage = Stages::all()
        .into_iter()
        .find(|stage| stage.name == name)
        .unwrap_or_else(|| panic!("no stage {name}"));
    let mut report = FrameReport {
        failures: Vec::new(),
        used_allowances: Vec::new(),
        matched_box_buttons: Vec::new(),
    };
    for scheme in Scheme::ALL {
        stage
            .inspect(scheme, |cut, rect, harness, nodes| {
                evaluate(
                    scheme,
                    cut.id,
                    "Stage",
                    rect,
                    harness.output(),
                    nodes,
                    &mut report,
                );
            })
            .unwrap_or_else(|err| panic!("inspect stage {name} in {}: {err}", scheme.name));
    }
    if !report.failures.is_empty() {
        let lines = format_failures(&report.failures);
        panic!("contrast guard failures:\n{}", lines.join("\n"));
    }
}

fn format_failures(failures: &[Violation]) -> Vec<String> {
    failures
        .iter()
        .map(|v| {
            format!(
                "{} · {} · {} · {} {} on {} = {:.2}:1 (< {:.1}:1) [{}]",
                v.theme,
                v.component,
                v.state,
                v.kind,
                hex_str(v.fg),
                hex_str(v.bg),
                v.ratio,
                v.min,
                v.detail
            )
        })
        .collect()
}

pub fn failures_in(
    scheme: &'static Scheme,
    component: &'static str,
    state: &'static str,
    draw: Draw,
) -> Vec<String> {
    let mut painted = Painted::new(scheme);
    let mut report = FrameReport {
        failures: Vec::new(),
        used_allowances: Vec::new(),
        matched_box_buttons: Vec::new(),
    };
    painted
        .inspect(draw, |_ctx, output, scope, nodes| {
            evaluate(scheme, component, state, scope, output, nodes, &mut report);
        })
        .unwrap_or_else(|err| panic!("inspect {component} in {}: {err}", scheme.name));
    format_failures(&report.failures)
}

pub fn box_button_components() -> &'static [&'static str] {
    BOX_BUTTON_COMPONENTS
}
