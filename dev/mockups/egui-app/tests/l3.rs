// The one test: draws the whole window at 1600 x 900 and writes pictures/l3.png.
use egui_kittest::Harness;
use prw_egui_mockup::app::App;

#[test]
fn l3_picture() {
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(prw_egui_mockup::setup)
        .build_eframe(|_cc| App::new(None));
    harness.run();
    let image = harness.render().expect("render the window");
    std::fs::create_dir_all("pictures").unwrap();
    image.save("pictures/l3.png").unwrap();
}
