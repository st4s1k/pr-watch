use crate::common::fixed::{REVIEWS_WORLD, TICKETS_WORLD};
use crate::common::painted::{painted, shapes, starting};
use crate::common::windowed::served;
use crate::history::sample_history;
use crate::look::pane_window_with;
use crate::minepictures;
use eframe::egui::{vec2, Rect, Shape};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::history::{HistoryAnswer, HistoryPr};
use prw_window::lastread::LastRead;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;

pub(crate) const LONG: &str = "Move the monthly report archive writer and its background clean-up planner behind one interface so that every retry path shares the same key";
pub(crate) const LONG_REPO: &str = "api-warehouses-service-of-the-northern-region";
pub(crate) const CLOSE_TO: f32 = 1.0;
const HIGH: f32 = 1500.0;

pub(crate) fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= CLOSE_TO
}

pub(crate) fn window(
    name: &str,
    width: f32,
    data: MyPrs,
    set_up: impl FnOnce(&mut App) + 'static,
) -> Harness<'static, App> {
    let feed = served(data, TICKETS_WORLD, REVIEWS_WORLD);
    pane_window_with(name, Pane::List, vec2(width, HIGH), feed, set_up)
}

pub(crate) fn stories() -> MyPrs {
    let raw = include_str!("worlds/my-prs-story-folded.json");
    let mut data = serde_json::from_str::<MyPrs>(raw).expect("the stories world");
    data.jira_signed_in = true;
    data
}

fn long_repos() -> MyPrs {
    let mut data = stories();
    for card in &mut data.band.cards {
        card.repo = LONG_REPO.into();
        card.title = LONG.into();
    }
    data
}

fn history_window(name: &str, width: f32, answer: HistoryAnswer) -> Harness<'static, App> {
    window(name, width, stories(), move |app| {
        app.state.history.set_answer(Some(answer));
        for fold in [
            Folds::history("all"),
            Folds::history_story("23", "KIT-140"),
            Folds::history_sprint("22"),
            Folds::history_sprint("none"),
        ] {
            app.state.folds.keep(&fold, true);
        }
    })
}

#[test]
fn a_slow_row_with_a_long_repo_keeps_its_state_and_a_short_link() {
    let mut data = long_repos();
    for card in &mut data.band.cards {
        card.last_read = Some(LastRead {
            age: "2 h".into(),
            when: "Mon 12:40".into(),
        });
    }
    let harness = window("shape-slow", 480.0, data, |_| ());
    let link = starting(&harness, "#243 \u{2197}").rect;
    let state = starting(&harness, "Not reviewed yet").rect;
    let button = harness.get_by_label("Open Detail for api#243").rect();
    assert!(close(state.center().y, link.center().y));
    assert!(state.right() <= link.left(), "{state:?} {link:?}");
    assert!(link.right() <= button.left(), "{link:?} {button:?}");
}

#[test]
fn a_long_repo_never_takes_the_room_of_the_titles() {
    for width in [700.0, 1100.0, 1600.0] {
        let harness = window("shape-repo", width, long_repos(), |_| ());
        for text in painted(&harness) {
            if text.words.starts_with(LONG) {
                assert!(
                    text.rect.width() >= theme::PR_TITLE_MIN,
                    "{width}: {:?}",
                    text.rect
                );
            }
        }
    }
}

#[test]
fn the_chat_buttons_of_stories_and_rows_stand_in_one_column() {
    for width in [480.0, 1600.0] {
        let harness = window("shape-chat", width, stories(), |_| ());
        let middle = |about: &str| {
            let label = format!("Chat about {about}");
            harness.get_by_label(&label).rect().center().x
        };
        let row = middle("api#243");
        for about in ["API-5", "API-8", "API-7"] {
            assert!(
                close(middle(about), row),
                "{width} {about}: {} against {row}",
                middle(about)
            );
        }
    }
}

#[test]
fn rebase_all_behind_starts_where_the_pane_title_does() {
    let harness = window("shape-rebase", 1100.0, minepictures::world(), |_| ());
    let title = starting(&harness, "My PRs 6").rect.left();
    let rebase = starting(&harness, "Rebase all behind").rect.left();
    assert!((title - rebase).abs() < 0.5, "{title} against {rebase}");
}

#[test]
fn history_days_and_links_stand_in_columns() {
    let harness = history_window("shape-history", 1600.0, sample_history());
    let links: Vec<_> = ["harbor #214", "harbor #209", "lantern #58", "quarry #27"]
        .map(|words| starting(&harness, words).rect)
        .into();
    let days: Vec<_> = ["16 Nov", "12 Nov", "5 Nov"]
        .map(|words| starting(&harness, words).rect)
        .into();
    for link in &links {
        assert!(close(link.left(), links[0].left()), "{links:?}");
    }
    for day in &days {
        assert!(close(day.right(), days[0].right()), "{days:?}");
    }
}

#[test]
fn the_last_history_branch_meets_the_first_line_of_its_row() {
    let harness = history_window("shape-elbow", 480.0, sample_history());
    let row = starting(&harness, "Drop the old report flag").rect;
    let guide = theme::tokens(&harness.ctx).guide;
    let ends: Vec<f32> = shapes(&harness.output().shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Path(path)
                if path.stroke.color == eframe::egui::epaint::ColorMode::Solid(guide) =>
            {
                path.points.last().map(|end| end.y)
            }
            _ => None,
        })
        .collect();
    assert!(
        ends.iter().any(|end| close(*end, row.center().y)),
        "{ends:?} against {row:?}"
    );
}

#[test]
fn a_history_story_says_its_key_once_and_links_only_with_an_address() {
    let mut answer = sample_history();
    answer.sprints[0].tickets[0].prs[0].url = String::new();
    let harness = history_window("shape-key", 1100.0, answer);
    let texts = painted(&harness);
    let keyed = texts.iter().filter(|text| text.words.contains("KIT-140"));
    assert_eq!(keyed.count(), 1);
    assert_eq!(starting(&harness, "lantern #58").words, "lantern #58");
}

fn many_prs(count: usize) -> Vec<HistoryPr> {
    let pr = |at: usize| HistoryPr {
        key: format!("acme/quarry#{at}"),
        title: format!("Fold the order {at}"),
        state: "merged".into(),
        day: format!("day {at}"),
        place: format!("quarry #{at}"),
        url: format!("https://github.com/acme/quarry/pull/{at}"),
    };
    (1000..1000 + count).map(pr).collect()
}

fn texts_laid_out(answer: HistoryAnswer) -> usize {
    let harness = window("shape-folded", 1100.0, stories(), move |app| {
        app.state.history.set_answer(Some(answer));
        app.state.folds.keep(&Folds::history("all"), true);
    });
    assert!(painted(&harness)
        .iter()
        .any(|text| text.words.starts_with("lantern #58")));
    let mut laid_out = 0;
    harness
        .ctx
        .fonts(|fonts| laid_out = fonts.num_galleys_in_cache());
    laid_out
}

#[test]
fn the_prs_of_a_folded_sprint_or_story_lay_out_no_text() {
    let mut answer = sample_history();
    answer.sprints[0].prs = many_prs(2);
    let few = texts_laid_out(answer.clone());

    let mut long_sprint = answer.clone();
    long_sprint.sprints[1].prs = many_prs(500);
    assert_eq!(texts_laid_out(long_sprint), few, "a folded sprint");

    let mut long_story = answer;
    long_story.sprints[0].stories[0].tickets[0].prs = many_prs(500);
    assert_eq!(texts_laid_out(long_story), few, "a folded story");
}

pub(crate) fn no_word_over_another(name: &str, width: f32, harness: &Harness<'_, App>) {
    let frame = Rect::from_min_size(eframe::egui::Pos2::ZERO, vec2(width, HIGH));
    let hits = prw_ui::collision::check(&harness.ctx, &harness.output().shapes, frame);
    assert!(hits.is_empty(), "{name} at {width}: {hits:?}");
}

#[test]
fn the_rows_and_history_draw_no_word_over_another() {
    for width in [480.0, 700.0, 1100.0, 1600.0] {
        let list = window("shape-list", width, long_repos(), |_| ());
        no_word_over_another("list", width, &list);
        let past = history_window("shape-past", width, sample_history());
        no_word_over_another("history", width, &past);
    }
}

#[test]
fn a_cut_row_link_stays_within_its_room_and_still_opens_its_url() {
    use prw_window::rowtext::{RowLink, RowSpot};
    let url = "https://example.test/browse/SHOP-12345";
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, crate::common::setup)
        .with_size(vec2(200.0, 60.0))
        .build_ui_state(
            move |ui, rect: &mut Rect| {
                let link = RowLink::blue("SHOP-12345", url);
                assert!(link.width(ui) > 30.0);
                *rect = link.show_within(
                    ui,
                    RowSpot {
                        left: 10.0,
                        cy: 24.0,
                    },
                    30.0,
                    "cut-link",
                );
            },
            Rect::NOTHING,
        );
    harness.run_steps(2);
    let rect = *harness.state();
    assert!(rect.width() <= 30.0, "{rect:?}");
    let at = rect.center();
    let input = harness.input_mut();
    input.events.push(eframe::egui::Event::PointerMoved(at));
    input.events.push(eframe::egui::Event::PointerButton {
        pos: at,
        button: eframe::egui::PointerButton::Primary,
        pressed: true,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    input.events.push(eframe::egui::Event::PointerButton {
        pos: at,
        button: eframe::egui::PointerButton::Primary,
        pressed: false,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    let mut opened = false;
    for _ in 0..4 {
        harness.step();
        opened |= harness.output().platform_output.commands.iter().any(|cmd| {
            matches!(
                cmd,
                eframe::egui::OutputCommand::OpenUrl(open) if open.url == url
            )
        });
    }
    assert!(opened, "clicking the cut link opens {url}");
}

#[test]
fn painted_gives_two_lines_of_a_wrapped_text_apart() {
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, crate::common::setup)
        .with_size(vec2(100.0, 100.0))
        .build_ui(|ui| {
            ui.add(
                eframe::egui::Label::new("first line words that wrap onto a second line").wrap(),
            );
        });
    harness.run_steps(2);
    let text = starting(&harness, "first line");
    assert!(text.rows.len() >= 2, "{:?}", text.rows);
    assert_ne!(text.rows[0].words, text.rows[1].words);
    assert!(
        text.rows[1].rect.top() > text.rows[0].rect.top(),
        "{:?}",
        text.rows
    );
}
