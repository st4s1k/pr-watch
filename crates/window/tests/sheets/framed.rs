use crate::common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use image::{imageops, RgbaImage};
use num_traits::ToPrimitive;
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::framelayout::FrameLayout;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const WINDOW: egui::Vec2 = egui::vec2(1400.0, 900.0);

#[derive(Clone, Copy)]
pub enum Pick {
    Every,
    First,
    Last,
    Within,
}

#[derive(Clone, Copy)]
pub struct Anchor {
    pub label: &'static str,
    pub pick: Pick,
}

impl Anchor {
    pub const fn every(label: &'static str) -> Self {
        Anchor {
            label,
            pick: Pick::Every,
        }
    }

    pub const fn first(label: &'static str) -> Self {
        Anchor {
            label,
            pick: Pick::First,
        }
    }

    pub const fn last(label: &'static str) -> Self {
        Anchor {
            label,
            pick: Pick::Last,
        }
    }

    pub const fn within(label: &'static str) -> Self {
        Anchor {
            label,
            pick: Pick::Within,
        }
    }

    fn rects(&self, harness: &Harness<'static, App>) -> Vec<egui::Rect> {
        let rect = |node: egui_kittest::Node<'_>| node.rect();
        match self.pick {
            Pick::Every => harness.query_all_by_label(self.label).map(rect).collect(),
            Pick::First => harness
                .query_all_by_label(self.label)
                .map(rect)
                .take(1)
                .collect(),
            Pick::Last => harness
                .query_all_by_label(self.label)
                .map(rect)
                .next_back()
                .into_iter()
                .collect(),
            Pick::Within => harness
                .query_all_by_label_contains(self.label)
                .map(rect)
                .collect(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Cut {
    pub id: &'static str,
    pub anchors: &'static [Anchor],
    pub air: f32,
}

impl Cut {
    pub fn frame(&self, harness: &Harness<'static, App>) -> Result<egui::Rect, String> {
        let mut frame: Option<egui::Rect> = None;
        for anchor in self.anchors {
            let found = anchor.rects(harness);
            if found.is_empty() {
                return Err(format!("{}: no \"{}\" in its pane", self.id, anchor.label));
            }
            for rect in found {
                frame = Some(frame.map_or(rect, |was| was.union(rect)));
            }
        }
        frame
            .map(|rect| rect.expand(self.air))
            .ok_or_else(|| format!("{}: names no anchor", self.id))
    }

    fn picture(&self, harness: &mut Harness<'static, App>) -> Result<RgbaImage, String> {
        let frame = self.frame(harness)?;
        let picture = harness.render()?;
        let scale = picture.width().to_f32().unwrap_or(WINDOW.x) / WINDOW.x;
        let clip = frame.intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW));
        let at = |v: f32| (v * scale).max(0.0).round().to_u32().unwrap_or(0);
        Ok(imageops::crop_imm(
            &picture,
            at(clip.left()),
            at(clip.top()),
            at(clip.width()),
            at(clip.height()),
        )
        .to_image())
    }
}

#[derive(Clone, Copy)]
pub enum Act {
    Click(&'static str),
    Hover(&'static str),
    Cut(Cut),
}

pub struct Shot {
    pub id: &'static str,
    pub picture: Option<RgbaImage>,
}

#[derive(Clone, Copy)]
pub struct Stage {
    pub name: &'static str,
    pub pane: Pane,
    pub world: &'static str,
    pub bottom: Option<f32>,
    pub acts: &'static [Act],
}

impl Stage {
    pub fn world(prs_json: &'static str) -> Fixed {
        let mut prs = serde_json::from_str::<MyPrs>(prs_json).expect("a valid my-prs world");
        prs.jira_signed_in = true;
        Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD)
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.acts
            .iter()
            .filter_map(|act| match act {
                Act::Cut(cut) => Some(cut.id),
                Act::Click(_) | Act::Hover(_) => None,
            })
            .collect()
    }

    pub fn layout_path(&self, scheme: &Scheme) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let call = NEXT.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("sheets")
            .join(format!("{}-{}-{pid}-{call}.json", self.name, scheme.id))
    }

    pub fn open(&self, scheme: &Scheme) -> Harness<'static, App> {
        let mut prw = Self::world(self.world);
        let mode = if scheme.dark { Mode::Dark } else { Mode::Light };
        prw.look = Some(Appearance {
            mode,
            dark: scheme.id.into(),
            light: scheme.id.into(),
            ..Appearance::default()
        });
        let layout = self.layout_path(scheme);
        if let Some(dir) = layout.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        if let Some(bottom) = self.bottom {
            let mut frame = FrameLayout::default();
            frame.sizes.bottom = bottom;
            std::fs::write(&layout, serde_json::to_string(&frame).unwrap()).unwrap();
        } else {
            let _ = std::fs::remove_file(&layout);
        }
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(WINDOW)
                .with_render_cursor(false)
                .build_eframe(|_cc| App::new(layout, Box::new(prw)));
        harness.run_steps(3);
        if matches!(self.pane, Pane::List | Pane::Detail | Pane::Tickets) {
            harness.state_mut().focus_pane(Pane::Detail);
        } else {
            harness.state_mut().close_pane(Pane::Detail);
        }
        harness.state_mut().focus_pane(self.pane);
        harness.run_steps(8);
        harness
    }

    pub fn step(&self, harness: &mut Harness<'static, App>, act: Act) -> Result<(), String> {
        let label = match act {
            Act::Click(label) | Act::Hover(label) => label,
            Act::Cut(_) => return Ok(()),
        };
        let node = harness
            .query_all_by_label_contains(label)
            .next()
            .ok_or_else(|| format!("{}: no \"{label}\" to act on", self.name))?;
        match act {
            Act::Click(_) => node.click(),
            Act::Hover(_) => node.hover(),
            Act::Cut(_) => {}
        }
        harness.run_steps(6);
        Ok(())
    }

    pub fn shots(&self, scheme: &Scheme, render: bool) -> Result<Vec<Shot>, String> {
        let mut harness = self.open(scheme);
        if theme::tokens(&harness.ctx) != scheme.palette {
            return Err(format!(
                "{}: {} did not take its theme",
                self.name, scheme.name
            ));
        }
        let mut shots = Vec::new();
        for act in self.acts {
            match act {
                Act::Cut(cut) if render => shots.push(Shot {
                    id: cut.id,
                    picture: Some(cut.picture(&mut harness)?),
                }),
                Act::Cut(cut) => {
                    cut.frame(&harness)?;
                    shots.push(Shot {
                        id: cut.id,
                        picture: None,
                    });
                }
                Act::Click(_) | Act::Hover(_) => self.step(&mut harness, *act)?,
            }
        }
        Ok(shots)
    }

    pub fn inspect(
        &self,
        scheme: &Scheme,
        mut on_cut: impl FnMut(Cut, egui::Rect, &Harness<'static, App>, &[super::guard::AccessNode]),
    ) -> Result<(), String> {
        let mut harness = self.open(scheme);
        if theme::tokens(&harness.ctx) != scheme.palette {
            return Err(format!(
                "{}: {} did not take its theme",
                self.name, scheme.name
            ));
        }
        for act in self.acts {
            match *act {
                Act::Cut(cut) => {
                    let rect = cut
                        .frame(&harness)?
                        .intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW));
                    let nodes = super::guard::nodes_of(&harness);
                    on_cut(cut, rect, &harness, &nodes);
                }
                other => self.step(&mut harness, other)?,
            }
        }
        Ok(())
    }
}
