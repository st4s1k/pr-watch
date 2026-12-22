use eframe::egui::vec2;
use egui_kittest::Harness;
use prw_dev::tables::{col, table, Cell, Row, Table};
use prw_dev::Board;
use std::cell::Cell as Count;
use std::rc::Rc;

#[test]
fn a_table_asks_each_row_for_its_buttons_once_a_draw() {
    let (asked, drawn) = (Rc::new(Count::new(0)), Rc::new(Count::new(0)));
    let (ask, draw) = (Rc::clone(&asked), Rc::clone(&drawn));
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 200.0))
        .build_ui_state(
            move |ui, b: &mut Board| {
                prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
                prw_dev::fonts::Fonts::install(ui.ctx());
                draw.set(draw.get() + 1);
                let act = |_: &str, _: &Row| {
                    ask.set(ask.get() + 1);
                    vec![vec!["queue".to_string()]]
                };
                let t = Table {
                    key: "ONCE",
                    columns: &[col("Title", Cell::Title)],
                    actions: &[(prw_ui::icons::Icon::Unpark, "Queue it, please")],
                    menu: &[],
                    act: &act,
                };
                let row = |title: &str| Row {
                    cells: vec![title.into()],
                    title: title.into(),
                    ..Row::default()
                };
                table(ui, b, t, vec![row("one"), row("two")]);
            },
            Board::new(serde_json::json!({})),
        );
    h.run_steps(3);
    assert_eq!(asked.get(), 2 * drawn.get());
}
