use crate::common;

use common::painted::{find, painted, starting};
use common::watching::{merged_world, window_sized, Watching};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::merged::MergedAnswer;
use prw_window::pane::Pane;

const PRICE: &str = "Use the live price";
const SIZE: egui::Vec2 = egui::vec2(480.0, 900.0);

fn reviews_at(name: &str, size: egui::Vec2, world: MergedAnswer) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_sized(name, prw.merged_answers(vec![Ok(world)]), size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    harness
}

#[test]
fn the_merged_heading_joins_the_band_above_and_counts_like_the_other_bands() {
    let harness = reviews_at("merged-look-head.json", SIZE, merged_world());
    let gap = |name: &str| {
        let name = find(&harness, name).rect;
        let count = painted(&harness)
            .into_iter()
            .filter(|text| text.rect.center().y - name.center().y < theme::TIGHT_GAP)
            .filter(|text| name.center().y - text.rect.center().y < theme::TIGHT_GAP)
            .filter(|text| text.rect.left() > name.right())
            .map(|text| text.rect.left())
            .fold(f32::INFINITY, f32::min);
        count - name.right()
    };
    assert_eq!(gap("Merged today"), gap("In review"));
    let last = harness.get_by_role_and_label(egui::Role::Button, "Not reviewed");
    let merged = harness.get_by_role_and_label(egui::Role::Button, "Merged today");
    assert_eq!(merged.rect().top(), last.rect().bottom());
}

#[test]
fn a_merged_title_gives_room_to_its_presses_only_while_they_show() {
    let mut world = merged_world();
    let title = "Keep one price table for the shop and the desk";
    world.prs.as_mut().unwrap().rows[0].title = title.into();
    let mut harness = reviews_at("merged-look-title.json", SIZE, world);
    let calm = starting(&harness, "Keep one").rect;
    harness.get_by_label(title).hover();
    harness.run_steps(3);
    let under = starting(&harness, "Keep one");
    let delete = harness.get_by_label("Delete branch \u{b7} 2 new commits");
    assert!(under.cut, "the presses take their room: {under:?}");
    assert!(
        under.rect.right() <= delete.rect().left(),
        "{under:?} {:?}",
        delete.rect()
    );
    assert!(
        calm.right() > delete.rect().left(),
        "with no presses the title runs on: {calm:?}"
    );
}

#[test]
fn every_line_of_a_refusal_starts_under_the_title() {
    let mut world = merged_world();
    let why = "feature/bump not deleted: GitHub keeps this branch, as a rule of the repo protects it, and only an owner can lift it (HTTP 422)";
    world.prs.as_mut().unwrap().rows[3].refused = Some(why.into());
    let harness = reviews_at("merged-look-refusal.json", SIZE, world);
    let title = find(&harness, "Bump the client").rect;
    let refusal = find(&harness, why);
    assert!(refusal.lines > 1, "{refusal:?}");
    assert_eq!(refusal.rect.left(), title.left());
    assert_eq!(refusal.ink_left, title.left());
}

#[test]
fn a_cut_merged_line_says_all_of_it_on_hover() {
    let mut world = merged_world();
    let meta =
        "by alexandra-kimberley-of-the-platform-team \u{b7} 11:20 after the freeze of the week";
    world.prs.as_mut().unwrap().rows[1].meta = meta.into();
    let mut harness = reviews_at("merged-look-meta.json", SIZE, world);
    let whole = format!("api #149 \u{b7} {meta}");
    harness.get_by_label(PRICE);
    let line = harness.get_by_label(&whole);
    let at = line.rect().center();
    harness.hover_at(at);
    harness.run_steps(8);
    assert_eq!(harness.query_all_by_label(&whole).count(), 2);
}

#[cfg(feature = "plus")]
#[test]
fn a_long_step_left_for_you_wraps_inside_the_pane() {
    let mut world = merged_world();
    let long = "Open the orders page as a customer with two open orders and check that both totals still match the export of last week";
    let row = &mut world.mine.as_mut().unwrap().rows[1];
    row.hand.as_mut().unwrap().steps[0].text = long.into();
    let mut harness = reviews_at("merged-look-steps.json", SIZE, world);
    harness.state_mut().focus_pane(Pane::List);
    harness.run_steps(8);
    let step = find(&harness, long);
    assert!(step.lines > 1, "{step:?}");
    assert!(step.rect.right() <= SIZE.x, "{step:?}");
}

fn pane_at(name: &str, pane: Pane, size: egui::Vec2, world: MergedAnswer) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_sized(name, prw.merged_answers(vec![Ok(world)]), size);
    harness.state_mut().close_pane(Pane::Detail);
    if pane == Pane::Reviews {
        harness.state_mut().close_pane(Pane::List);
    }
    harness.state_mut().focus_pane(pane);
    harness.run_steps(8);
    harness
}

fn opened_urls(harness: &Harness<'_, App>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn merged_today_links_each_pr_by_its_number_and_title_opens_nothing() {
    let cases = [
        (
            Pane::List,
            "api #358 \u{2197}",
            "Fix the export",
            "https://github.com/acme/api/pull/358",
        ),
        (
            Pane::Reviews,
            "web #75 \u{2197}",
            "Keep the cart across sign-in",
            "https://github.com/acme/web/pull/75",
        ),
    ];
    for (pane, link_text, title_text, url) in cases {
        for width in [SIZE.x, 1100.0] {
            let mut harness = pane_at(
                "merged-link-pr.json",
                pane,
                egui::vec2(width, 900.0),
                merged_world(),
            );
            let t = theme::tokens(&harness.ctx);
            let link = find(&harness, link_text);
            assert_eq!(link.colour, t.blue, "{pane:?} {width}: {link:?}");
            harness.get_by_label(title_text).click();
            harness.step();
            assert!(
                opened_urls(&harness).is_empty(),
                "title click opened a url at {pane:?} {width}"
            );
            harness.get_by_label(link_text).click();
            harness.step();
            assert_eq!(
                opened_urls(&harness),
                [url],
                "link click at {pane:?} {width}"
            );
        }
    }
}

#[test]
fn a_narrow_merged_row_cuts_the_repo_first_and_keeps_number_who_and_time() {
    let mut world = merged_world();
    let long = "warehouse-shipping-notifications-api";
    let row = &mut world.prs.as_mut().unwrap().rows[0];
    row.repo = long.into();
    let mut harness = pane_at(
        "merged-narrow-repo.json",
        Pane::Reviews,
        egui::vec2(400.0, 900.0),
        world,
    );
    let repo = starting(&harness, "warehouse");
    assert!(repo.cut, "{repo:?}");
    let number = find(&harness, "#75 \u{2197}");
    let who = find(&harness, "by sam");
    let when = find(&harness, "14:41");
    assert!(!number.cut, "{number:?}");
    assert!(!who.cut, "{who:?}");
    assert!(!when.cut, "{when:?}");
    harness.hover_at(repo.rect.center());
    harness.run_steps(8);
    assert!(
        painted(&harness)
            .iter()
            .any(|text| text.words.contains(long)),
        "hover must show whole repo name"
    );
}

#[test]
fn narrow_merged_heading_links_align_with_row_titles_and_stand_wide_gap_apart() {
    for (pane, title_text) in [
        (Pane::List, "Fix the export"),
        (Pane::Reviews, "Keep the cart across sign-in"),
    ] {
        let narrow = pane_at(
            "merged-head-narrow.json",
            pane,
            egui::vec2(400.0, 900.0),
            merged_world(),
        );
        let branches = find(&narrow, "Delete merged branches\u{2026}");
        let clear = find(&narrow, "Clear all");
        let title = find(&narrow, title_text);
        assert!(
            (branches.ink_left - title.ink_left).abs() <= 1.0,
            "{pane:?} narrow: branches {} vs title {}",
            branches.ink_left,
            title.ink_left
        );
        let narrow_gap = clear.rect.left() - branches.rect.right();
        assert!(
            (narrow_gap - theme::WIDE_GAP).abs() <= 1.0,
            "{pane:?} narrow gap {narrow_gap}"
        );
        let wide = pane_at(
            "merged-head-wide.json",
            pane,
            egui::vec2(1100.0, 900.0),
            merged_world(),
        );
        let branches_w = find(&wide, "Delete merged branches\u{2026}");
        let clear_w = find(&wide, "Clear all");
        let wide_gap = clear_w.rect.left() - branches_w.rect.right();
        assert!(
            (wide_gap - theme::WIDE_GAP).abs() <= 1.0,
            "{pane:?} wide gap {wide_gap}"
        );
    }
}

#[test]
fn a_refused_merged_row_keeps_its_pitch_and_leaves_the_gap_under_the_refusal() {
    let mut world = merged_world();
    let rows = &mut world.prs.as_mut().unwrap().rows;
    let mut after = rows[0].clone();
    after.key = "web#82".into();
    after.number = prw_types::PrNumber::new(82);
    after.title = "Row right after refusal".into();
    rows.push(after);
    let harness = pane_at(
        "merged-refusal-pitch.json",
        Pane::Reviews,
        egui::vec2(1100.0, 900.0),
        world,
    );
    let line_two = find(&harness, "web #81 \u{2197}");
    let refusal = starting(&harness, "feature/bump not deleted:");
    let next_title = find(&harness, "Row right after refusal");
    let to_refusal = refusal.baseline - line_two.baseline;
    let to_next = next_title.baseline - refusal.baseline;
    assert!(
        (to_refusal - 18.0).abs() <= 1.0,
        "refusal pitch {to_refusal} (line2 {}, refusal {})",
        line_two.baseline,
        refusal.baseline
    );
    assert!(
        to_refusal < to_next,
        "to_refusal {to_refusal} must be smaller than to_next {to_next}"
    );
}

#[test]
fn merged_heading_hovers_folds_on_empty_space_and_keeps_links_clickable() {
    use prw_window::merged::MergedPress;

    let click_pos = |harness: &mut Harness<'static, App>, pos: egui::Pos2| {
        harness.hover_at(pos);
        harness.drag_at(pos);
        harness.drop_at(pos);
        harness.run_steps(4);
    };

    for width in [1100.0, 400.0] {
        let (prw, seen) = Watching::new();
        let mut harness = window_sized(
            &format!("merged-band-hover-{width}.json"),
            prw.merged_answers(vec![Ok(merged_world())]),
            egui::vec2(width, 900.0),
        );
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Reviews);
        harness.run_steps(8);

        let band = harness
            .get_by_role_and_label(egui::Role::Button, "Merged today")
            .rect();
        let empty = if width < theme::ROW_BREAK {
            egui::pos2(band.right() - 24.0, band.top() + theme::HEAD_ROW / 2.0)
        } else {
            band.center()
        };
        harness.hover_at(empty);
        harness.run_steps(3);
        let t = theme::tokens(&harness.ctx);
        let has_hover_fill = harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(rect)
                if rect.fill == t.band_hover && rect.rect.width() >= band.width() - 1.0)
        });
        assert!(
            has_hover_fill,
            "{width}: hovering empty space on Merged today must paint band_hover"
        );
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            egui::CursorIcon::PointingHand,
            "{width}: Merged today band shows pointing hand on hover"
        );

        harness
            .get_by_label("Delete merged branches\u{2026}")
            .click();
        harness.run_steps(4);
        assert!(
            harness.query_by_label(PRICE).is_some(),
            "{width}: clicking Delete merged branches must not collapse the band"
        );
        harness.key_press(egui::Key::Escape);
        harness.run_steps(4);

        click_pos(&mut harness, empty);
        assert!(
            harness.query_by_label(PRICE).is_none(),
            "{width}: clicking empty space on the band collapses it"
        );

        let folded_band = harness
            .get_by_role_and_label(egui::Role::Button, "Merged today")
            .rect();
        click_pos(&mut harness, folded_band.center());
        assert!(
            harness.query_by_label(PRICE).is_some(),
            "{width}: clicking again expands the band"
        );

        harness.get_by_label("Clear all").click();
        harness.run_steps(4);
        assert!(
            seen.lock()
                .unwrap()
                .merged_presses
                .iter()
                .any(|press| matches!(press, MergedPress::Clear(_))),
            "{width}: clicking Clear all still triggers Clear action"
        );
    }
}
