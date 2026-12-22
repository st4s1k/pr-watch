use crate::common::fixed::{REVIEWS_WORLD, TICKETS_WORLD};
use crate::common::windowed::served;
use crate::history::sample_history;
use crate::look::pane_window_with;
use crate::minepictures;
use eframe::egui::{epaint::ClippedShape, epaint::TextShape, vec2, Color32, Rect, Shape};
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

pub(crate) struct Drawn {
    pub(crate) words: String,
    pub(crate) rect: Rect,
    pub(crate) ink_left: f32,
    pub(crate) ink: Color32,
    pub(crate) faded: bool,
    pub(crate) cut: bool,
    pub(crate) lines: Vec<String>,
}

impl Drawn {
    fn of(text: &TextShape) -> Self {
        let ink = text
            .galley
            .job
            .sections
            .first()
            .map(|section| section.format.color);
        let line = |row: &eframe::egui::epaint::text::PlacedRow| row.text().clone();
        let first = &text.galley.rows[0];
        Self {
            ink_left: text.pos.x + first.pos.x + first.visuals.mesh_bounds.left(),
            words: text.galley.text().replace('\u{a0}', " "),
            rect: text.galley.rect.translate(text.pos.to_vec2()),
            ink: ink.unwrap_or(text.fallback_color),
            faded: text.opacity_factor < 1.0,
            cut: text.galley.elided,
            lines: text.galley.rows.iter().map(line).collect(),
        }
    }
}

fn shapes_in<'a>(shape: &'a Shape, found: &mut Vec<&'a Shape>) {
    if let Shape::Vec(shapes) = shape {
        for one in shapes {
            shapes_in(one, found);
        }
    } else {
        found.push(shape);
    }
}

pub(crate) fn shapes(clipped: &[ClippedShape]) -> Vec<&Shape> {
    let mut found = Vec::new();
    for one in clipped {
        shapes_in(&one.shape, &mut found);
    }
    found
}

pub(crate) fn drawn<S>(harness: &Harness<'_, S>) -> Vec<Drawn> {
    shapes(&harness.output().shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) if !text.galley.text().trim().is_empty() => Some(Drawn::of(text)),
            _ => None,
        })
        .collect()
}

pub(crate) fn starting(texts: &[Drawn], words: &str) -> Rect {
    one(texts, words).rect
}

pub(crate) fn one<'a>(texts: &'a [Drawn], words: &str) -> &'a Drawn {
    texts
        .iter()
        .find(|text| text.words.starts_with(words))
        .unwrap_or_else(|| {
            let all: Vec<_> = texts.iter().map(|text| &text.words).collect();
            panic!("no {words:?} among {all:?}")
        })
}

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
    let texts = drawn(&harness);
    let link = starting(&texts, "#243 \u{2197}");
    let state = starting(&texts, "Not reviewed yet");
    let button = harness.get_by_label("Open Detail for api#243").rect();
    assert!(close(state.center().y, link.center().y));
    assert!(state.right() <= link.left(), "{state:?} {link:?}");
    assert!(link.right() <= button.left(), "{link:?} {button:?}");
}

#[test]
fn a_long_repo_never_takes_the_room_of_the_titles() {
    for width in [700.0, 1100.0, 1600.0] {
        let harness = window("shape-repo", width, long_repos(), |_| ());
        for text in drawn(&harness) {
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
    let texts = drawn(&harness);
    let title = one(&texts, "My PRs 6").rect.left();
    let rebase = starting(&texts, "Rebase all behind").left();
    assert!((title - rebase).abs() < 0.5, "{title} against {rebase}");
}

#[test]
fn history_days_and_links_stand_in_columns() {
    let harness = history_window("shape-history", 1600.0, sample_history());
    let texts = drawn(&harness);
    let links: Vec<_> = ["harbor #214", "harbor #209", "lantern #58", "quarry #27"]
        .map(|words| starting(&texts, words))
        .into();
    let days: Vec<_> = ["16 Nov", "12 Nov", "5 Nov"]
        .map(|words| starting(&texts, words))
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
    let row = starting(&drawn(&harness), "Drop the old report flag");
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
    let texts = drawn(&harness);
    let keyed = texts.iter().filter(|text| text.words.contains("KIT-140"));
    assert_eq!(keyed.count(), 1);
    assert_eq!(one(&texts, "lantern #58").words, "lantern #58");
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
    assert!(drawn(&harness)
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
