use egui::vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use num_traits::ToPrimitive;
use prw_ui::stepbar::{step_bar, Seg};
use prw_ui::theme::{self, Tone, SPRING_NIGHT, STEP_BAR_GAP};
use prw_ui::themes::Scheme;

const ROOM: f32 = 200.0;
const MARGIN: f32 = 8.0;

fn bar_of(what: &'static str, segs: &'static [Seg]) -> Harness<'static> {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, |_| {})
        .with_size(vec2(ROOM, 24.0))
        .build_ui(move |ui| {
            step_bar(ui, what, segs);
        });
    harness.run();
    harness
}

fn bar(segs: &'static [Seg]) -> Harness<'static> {
    bar_of("Review steps", segs)
}

#[test]
fn the_label_counts_the_done_parts() {
    let harness = bar(&[Seg::Done, Seg::Done, Seg::Now, Seg::Wait]);
    assert!(harness
        .query_by_label("Review steps: 2 of 4 done")
        .is_some());
}

#[test]
fn the_label_names_what_the_steps_are() {
    let harness = bar_of(
        "Ticket steps",
        &[Seg::Done, Seg::Done, Seg::Held, Seg::Wait, Seg::Wait],
    );
    assert!(harness
        .query_by_label("Ticket steps: 2 of 5 done")
        .is_some());
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn each_part_is_painted_in_its_colour() {
    const SEGS: [Seg; 5] = [Seg::Done, Seg::Now, Seg::Held, Seg::Wait, Seg::Skip];
    let mut harness = bar(&SEGS);
    let image = harness.render().expect("render");
    let t = &SPRING_NIGHT;
    let wanted = [
        Tone::Green.colour(t),
        Tone::Blue.colour(t),
        Tone::Amber.colour(t),
        t.raised_edge,
        t.hair,
    ];
    let each = (ROOM - 2.0 * MARGIN - STEP_BAR_GAP * 4.0) / 5.0;
    for (at, colour) in wanted.iter().enumerate() {
        let x = MARGIN + at.to_f32().unwrap_or_default() * (each + STEP_BAR_GAP) + each / 2.0;
        let pixel = image.get_pixel(
            x.to_u32().unwrap_or_default(),
            (MARGIN + 2.0).to_u32().unwrap_or_default(),
        );
        assert_eq!(pixel.0, colour.to_array(), "part {at}");
    }
}

#[test]
fn a_waiting_step_is_seen_on_every_ground_a_step_bar_lies_on() {
    let mut short = Vec::new();
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let wait = Seg::Wait.colour(p);
        for (ground_name, ground) in [("bg", p.bg), ("panel", p.panel), ("card", p.card)] {
            let got = theme::contrast(wait, ground);
            if got < 3.0 {
                short.push(format!("{}: {ground_name} {got:.2}", scheme.name));
            }
        }
        assert_ne!(wait, Seg::Skip.colour(p), "{}", scheme.name);
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}
