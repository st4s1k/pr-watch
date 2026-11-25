// The board in a window of its own, from the day case (tests/progress/day) read here: `cargo run --example show` in
// dev/board-window. The case is copied to a folder of its own with no repo above it, so the git parts of the read are red.
// Its buttons only record their press.
use prw_dev::reader::moment::fill;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::json;
use std::fs;
use std::path::Path;

/// The files of `from` under `to`, folders made
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let at = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &at);
        } else {
            fs::copy(entry.path(), at).unwrap();
        }
    }
}

fn main() -> eframe::Result {
    let day = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/progress/day");
    let tools = std::env::temp_dir()
        .join(format!("board-window-show-{}", std::process::id()))
        .join("dev");
    copy(&day, &tools);
    let moment = Moment::made_up(&tools, &day);
    let (clone, now) = (
        tools.parent().unwrap().to_path_buf(),
        moment.zoned.timestamp().as_second(),
    );
    for record in fs::read_dir(tools.join("home/.claude/sessions"))
        .unwrap()
        .flatten()
    {
        fs::write(
            record.path(),
            fill(&fs::read_to_string(record.path()).unwrap(), &clone, now),
        )
        .unwrap();
    }
    let mut read = json!({});
    moment.overlay(&mut Kept::default(), &mut read);
    prw_dev::chart::Chart::fill_in(
        &mut read,
        &jiff::tz::TimeZone::get("Europe/Chisinau").expect("the zone"),
    );
    let _ = fs::remove_dir_all(tools.parent().unwrap());
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("pr-watch dev")
            .with_inner_size([1100.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "pr-watch dev",
        options,
        Box::new(|_| Ok(Box::new(Board::new(read)))),
    )
}
