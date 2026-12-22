use crate::common::Cutout;
use eframe::egui::{pos2, Rect};
use image::RgbaImage;

fn cut(part: Rect) -> Option<Cutout> {
    Cutout::of(part, 2.0, &RgbaImage::new(400, 300))
}

fn part(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

#[test]
fn a_part_inside_the_picture_is_cut_whole() {
    assert_eq!(
        cut(part(10.0, 20.0, 60.0, 50.0)),
        Some(Cutout {
            across: 20..120,
            down: 40..100,
        })
    );
}

#[test]
fn a_part_half_over_the_right_edge_is_cut_at_the_edge() {
    assert_eq!(
        cut(part(150.0, 20.0, 250.0, 50.0)),
        Some(Cutout {
            across: 300..400,
            down: 40..100,
        })
    );
}

#[test]
fn a_part_below_the_picture_gives_no_cut() {
    assert_eq!(cut(part(10.0, 160.0, 60.0, 190.0)), None);
}

#[test]
fn a_part_at_a_negative_place_starts_at_0_and_keeps_its_size() {
    assert_eq!(
        cut(part(-10.0, -5.0, 40.0, 25.0)),
        Some(Cutout {
            across: 0..100,
            down: 0..60,
        })
    );
}

#[test]
fn a_part_wholly_left_of_the_picture_gives_no_cut() {
    assert_eq!(cut(part(-60.0, 20.0, -10.0, 50.0)), None);
}
