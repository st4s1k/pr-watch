// Pictures of the board for looking at it, not checks: with BOARD_PICTURES=<folder>, the whole board at 72 dpi and
// parts of it at 144 dpi, in the states worth a look.
use board_window::{drawn, saved, Board};
use eframe::egui::{self, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness(b: Board, width: f32, high: f32, ppp: f32) -> Harness<'static, Board> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, high))
        .with_pixels_per_point(ppp)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    h.run_steps(6);
    h
}

fn board(fold: &[&str]) -> Board {
    let mut b = Board::new(saved());
    for f in fold {
        b.fold(f);
    }
    b
}

fn tall(h: &mut Harness<'static, Board>) {
    let foot = drawn(&h.ctx)
        .iter()
        .map(|d| d.frame.max.y)
        .fold(0.0, f32::max);
    let w = h.ctx.content_rect().width();
    h.set_size(egui::vec2(w, foot + 60.0));
    h.run_steps(4);
}

fn card(h: &Harness<'static, Board>, key: &str) -> Rect {
    drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == key)
        .map(|d| d.frame)
        .unwrap_or(Rect::NOTHING)
}

fn shot(h: &mut Harness<'static, Board>, folder: &str, name: &str, around: Option<Rect>) {
    let img = h.render().expect("render");
    let ppp = h.ctx.pixels_per_point();
    let r = around
        .map(|r| r.expand(16.0))
        .unwrap_or(h.ctx.content_rect())
        .intersect(h.ctx.content_rect());
    let (x, y) = ((r.min.x * ppp) as u32, (r.min.y * ppp) as u32);
    let w = ((r.width() * ppp) as u32).min(img.width() - x);
    let high = ((r.height() * ppp) as u32).min(img.height() - y);
    image::imageops::crop_imm(&img, x, y, w, high)
        .to_image()
        .save(format!("{folder}/{name}.png"))
        .expect("save");
}

#[test]
fn pictures() {
    let Ok(f) = std::env::var("BOARD_PICTURES") else {
        return;
    };
    let f = f.as_str();
    let mut h = harness(board(&[]), 1100.0, 900.0, 1.0);
    tall(&mut h);
    shot(&mut h, f, "look-whole", None);

    let mut h = harness(board(&[]), 1100.0, 1250.0, 2.0);
    shot(&mut h, f, "look-top", None);

    // Settings, Notifications, Errors and Sessions open, the rest folded
    let mut h = harness(
        board(&[
            "SETTINGS",
            "NOTIFICATIONS",
            "ERRORS",
            "SESSIONS",
            "USAGE",
            "WAITING",
            "RELEASED",
            "FEATURES",
            "BUGS",
            "TESTS",
            "RUST",
        ]),
        1100.0,
        1500.0,
        2.0,
    );
    let upto = Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(1100.0, card(&h, "SESSIONS").max.y),
    );
    shot(&mut h, f, "look-open", Some(upto));

    // the lanes: the top folded
    let mut h = harness(
        board(&["RUNNERS", "USAGE", "WAITING", "RELEASED"]),
        1100.0,
        1700.0,
        2.0,
    );
    let queue = card(&h, "FEATURES QUEUE");
    h.hover_at(egui::pos2(queue.center().x, queue.min.y + 110.0));
    h.run_steps(4);
    shot(&mut h, f, "look-lanes", None);

    // the chart under the pointer
    let mut h = harness(board(&["RUNNERS"]), 1100.0, 1100.0, 2.0);
    let chart = card(&h, "WEEK CHART");
    h.hover_at(chart.lerp_inside(egui::vec2(0.3, 0.5)));
    h.run_steps(4);
    let usage = card(&h, "USAGE");
    shot(&mut h, f, "look-chart-hover", Some(usage));

    // a narrow window
    let mut h = harness(board(&[]), 640.0, 1400.0, 2.0);
    shot(&mut h, f, "look-narrow", None);
}

// The numbers of the ux check (dev/mockups/board-window/ux-check.md): with BOARD_MEASURE set, where each part starts
// (in the first screen of a 900 high window or not), how wide the cards and the week chart are, and the sizes and
// distances on the frequent paths, in points. Printed, not checked.
#[test]
fn measures() {
    if std::env::var("BOARD_MEASURE").is_err() {
        return;
    }
    let size = |r: Rect| format!("{:.0} x {:.0}", r.width(), r.height());
    let fitts = |from: egui::Pos2, to: Rect| {
        let d = from.distance(to.center());
        format!(
            "{d:.0} pt, {:.1} bits",
            (d / to.width().min(to.height()) + 1.0).log2()
        )
    };
    for width in [1100.0, 640.0, 1700.0] {
        let h = harness(board(&[]), width, 900.0, 1.0);
        println!("== {width} wide, 900 high, as it opens");
        for d in drawn(&h.ctx).iter().filter(|d| !d.key.contains(' ')) {
            let seen = if d.frame.min.y < 900.0 {
                "in the first screen"
            } else {
                ""
            };
            println!(
                "{:<14} {:>5.0} to {:>5.0} {seen}",
                d.key, d.frame.min.y, d.frame.max.y
            );
        }
        let (cards, chart) = (
            drawn(&h.ctx)
                .iter()
                .fold(Rect::NOTHING, |r, d| r.union(d.frame)),
            card(&h, "WEEK CHART"),
        );
        println!(
            "The cards: {:.0} to {:.0}, the week chart {:.0} wide",
            cards.min.x,
            cards.max.x,
            chart.width()
        );
        // a runner's row: from its state, where the eye is, to its Pause
        let state = h
            .get_all_by_label("Waits for room")
            .next()
            .map(|n| n.rect());
        let pause = h.get_all_by_label("Pause").next().map(|n| n.rect()); // the first runner's row
        if let (Some(s), Some(p)) = (state, pause) {
            println!("A runner's Pause from its state: {}", fitts(s.center(), p));
        }
        let all = h
            .get_all_by_label("Pause")
            .map(|n| n.rect())
            .collect::<Vec<_>>();
        println!(
            "Pause buttons: {}",
            all.iter()
                .map(|r| format!("{} at {:.0},{:.0}", size(*r), r.min.x, r.min.y))
                .collect::<Vec<_>>()
                .join("; ")
        );
        let session = h.query_all_by_label("Session").next().map(|n| n.rect());
        println!("Session: {}", session.map(size).unwrap_or_default());
    }
    // a queue's row under the pointer: from where the eye reads its title to its Park and VIP
    let mut h = harness(
        board(&["RUNNERS", "USAGE", "WAITING", "RELEASED"]),
        1100.0,
        1700.0,
        1.0,
    );
    let queue = card(&h, "FEATURES QUEUE");
    let eye = egui::pos2(queue.min.x + 160.0, queue.min.y + 110.0);
    h.hover_at(eye);
    h.run_steps(4);
    for name in ["Park", "VIP"] {
        let at = h.query_all_by_label(name).next().map(|n| n.rect());
        if let Some(r) = at {
            println!(
                "{name} on the hovered row: {}, from the title {}",
                size(r),
                fitts(eye, r)
            );
        }
    }
    let next = h
        .get_all_by_label("Next page")
        .next()
        .map(|n| n.rect())
        .unwrap_or(Rect::NOTHING);
    println!("Next page: {}", size(next));
    let fold = drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == "FEATURES")
        .map(|d| d.frame)
        .unwrap_or(Rect::NOTHING);
    println!(
        "A lane's header, the fold target: {} wide, 34 high",
        fold.width().round()
    );
}
