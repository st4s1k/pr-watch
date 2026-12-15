use egui::emath::TSTransform;
use egui::epaint::{ClippedShape, Shape};
use egui::{Context, Id, LayerId, Order, Rect, Ui};
use std::fmt::Write as _;
use std::sync::Arc;

pub const BADGE_LAYER: &str = "prw-icon-rail-badge";

const WATCH_KEY: &str = "prw-collision-watch-installed";
const SNAPSHOT_KEY: &str = "prw-collision-snapshot";

#[derive(Clone, Debug)]
pub struct TextBox {
    pub text: String,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub enum Collision {
    Overlap {
        layer: String,
        first: TextBox,
        second: TextBox,
    },
    Overflow {
        layer: String,
        item: TextBox,
        frame: Rect,
    },
}

#[derive(Clone)]
struct CapturedBox {
    shape_id: usize,
    text: String,
    vis: Rect,
    bounds: Rect,
    clip: Rect,
}

#[derive(Clone)]
struct LayerBoxes {
    name: String,
    boxes: Vec<CapturedBox>,
}

#[derive(Clone, Default)]
struct Snapshot {
    layers: Vec<LayerBoxes>,
}

pub fn watch(ctx: &Context) {
    let installed = ctx
        .data(|d| d.get_temp::<bool>(Id::unique(WATCH_KEY)))
        .unwrap_or(false);
    if installed {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(Id::unique(WATCH_KEY), true));
    ctx.on_end_pass("prw-collision-watch", Arc::new(capture));
}

fn capture(ui: &mut Ui) {
    let ctx = ui.ctx();
    let badge_id = Id::unique(BADGE_LAYER);
    let mut layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
    for extra in [ui.layer_id(), LayerId::background()] {
        if !layers.contains(&extra) {
            layers.push(extra);
        }
    }
    let mut collected = Vec::new();
    for layer_id in layers {
        if matches!(layer_id.order, Order::Tooltip | Order::Debug) || layer_id.id == badge_id {
            continue;
        }
        let to_global = ctx.layer_transform_to_global(layer_id);
        let boxes = ctx.graphics(|g| {
            g.get(layer_id)
                .map(|list| collect_entries(list.all_entries(), to_global))
                .unwrap_or_default()
        });
        if !boxes.is_empty() {
            collected.push(LayerBoxes {
                name: layer_id.short_debug_format(),
                boxes,
            });
        }
    }
    ctx.data_mut(|d| {
        d.insert_temp(Id::unique(SNAPSHOT_KEY), Snapshot { layers: collected });
    });
}

fn collect_entries<'a>(
    entries: impl Iterator<Item = &'a ClippedShape>,
    to_global: Option<TSTransform>,
) -> Vec<CapturedBox> {
    let mut boxes = Vec::new();
    let mut next_shape_id = 0usize;
    for clipped in entries {
        let xform = to_global.map_or(clipped.transform_after_tessellation, |g| {
            g * clipped.transform_after_tessellation
        });
        let clip = xform * clipped.clip_rect;
        walk_shape(&clipped.shape, clip, xform, &mut next_shape_id, &mut boxes);
    }
    boxes
}

fn walk_shape(
    shape: &Shape,
    clip: Rect,
    xform: TSTransform,
    next_shape_id: &mut usize,
    out: &mut Vec<CapturedBox>,
) {
    match shape {
        Shape::Text(text) => {
            if text.galley.text().trim().is_empty() {
                return;
            }
            let shape_id = *next_shape_id;
            *next_shape_id += 1;
            if text.galley.rows.len() > 1 {
                let offset = text.pos.to_vec2();
                for row in &text.galley.rows {
                    let row_text = row.text();
                    if row.glyphs.is_empty() || row_text.trim().is_empty() {
                        continue;
                    }
                    let bounds = xform * row.rect_without_leading_space().translate(offset);
                    let vis = bounds.intersect(clip);
                    if vis.is_positive() && vis.width() > 0.5 && vis.height() > 0.5 {
                        out.push(CapturedBox {
                            shape_id,
                            text: row_text,
                            vis,
                            bounds,
                            clip,
                        });
                    }
                }
            } else {
                let bounds = xform * text.visual_bounding_rect();
                let vis = bounds.intersect(clip);
                if vis.is_positive() && vis.width() > 0.5 && vis.height() > 0.5 {
                    out.push(CapturedBox {
                        shape_id,
                        text: text.galley.text().to_owned(),
                        vis,
                        bounds,
                        clip,
                    });
                }
            }
        }
        Shape::Vec(shapes) => {
            for one in shapes {
                walk_shape(one, clip, xform, next_shape_id, out);
            }
        }
        _ => {}
    }
}

pub fn check(ctx: &Context, shapes: &[ClippedShape], frame_rect: Rect) -> Vec<Collision> {
    let snapshot = ctx.data(|d| d.get_temp::<Snapshot>(Id::unique(SNAPSHOT_KEY)));
    let layers = match snapshot {
        Some(snapshot) => snapshot.layers,
        None => vec![LayerBoxes {
            name: "all".to_owned(),
            boxes: collect_entries(shapes.iter(), None),
        }],
    };
    let mut found = Vec::new();
    for layer in &layers {
        for item in &layer.boxes {
            let left_over = item.vis.left() < frame_rect.left() - 1.0
                || (item.bounds.left() < frame_rect.left() - 1.0
                    && item.clip.left() <= frame_rect.left() + 1.0);
            let right_over = item.vis.right() > frame_rect.right() + 1.0
                || (item.bounds.right() > frame_rect.right() + 1.0
                    && item.clip.right() >= frame_rect.right() - 1.0);
            if left_over || right_over {
                found.push(Collision::Overflow {
                    layer: layer.name.clone(),
                    item: TextBox {
                        text: item.text.clone(),
                        rect: item.bounds,
                    },
                    frame: frame_rect,
                });
            }
        }
        for (i, first) in layer.boxes.iter().enumerate() {
            for second in &layer.boxes[i + 1..] {
                if first.shape_id == second.shape_id {
                    continue;
                }
                let cut = first.vis.intersect(second.vis);
                if cut.width() > 1.0 && cut.height() > 1.0 {
                    found.push(Collision::Overlap {
                        layer: layer.name.clone(),
                        first: TextBox {
                            text: first.text.clone(),
                            rect: first.vis,
                        },
                        second: TextBox {
                            text: second.text.clone(),
                            rect: second.vis,
                        },
                    });
                }
            }
        }
    }
    found
}

pub fn assert_no_collisions(ctx: &Context, shapes: &[ClippedShape], frame_rect: Rect) {
    let found = check(ctx, shapes, frame_rect);
    if found.is_empty() {
        return;
    }
    let mut msg = String::new();
    for one in &found {
        match one {
            Collision::Overlap {
                layer,
                first,
                second,
            } => {
                let _ = writeln!(
                    msg,
                    "overlap in [{layer}]: {:?} {:?} vs {:?} {:?}",
                    first.text, first.rect, second.text, second.rect
                );
            }
            Collision::Overflow { layer, item, frame } => {
                let _ = writeln!(
                    msg,
                    "overflow in [{layer}]: {:?} {:?} past frame {:?}",
                    item.text, item.rect, frame
                );
            }
        }
    }
    panic!("layout collisions:\n{msg}");
}
