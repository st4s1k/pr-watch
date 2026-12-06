use prw_dev::reader::moment::fill;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::json;
use std::error::Error;
use std::fs;
use std::path::Path;

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let at = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &at)?;
        } else {
            fs::copy(entry.path(), at)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let day = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/progress/day");
    let root = std::env::temp_dir().join(format!("board-window-show-{}", std::process::id()));
    let tools = root.join("dev");
    copy(&day, &tools)?;
    let moment = Moment::made_up(&tools, &day);
    let now = moment.zoned.timestamp().as_second();
    for record in fs::read_dir(tools.join("home/.claude/sessions"))?.flatten() {
        fs::write(
            record.path(),
            fill(&fs::read_to_string(record.path())?, &root, now),
        )?;
    }
    let mut read = json!({});
    moment.overlay(&mut Kept::default(), &mut read);
    prw_dev::chart::Chart::fill_in(&mut read, &jiff::tz::TimeZone::get("Europe/Chisinau")?);
    let _ = fs::remove_dir_all(&root);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("pr-watch dev")
            .with_inner_size([1100.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "pr-watch dev",
        options,
        Box::new(|cc| {
            prw_dev::fonts::Fonts::attach_system_fallback(&cc.egui_ctx);
            Ok(Box::new(Board::new(read)))
        }),
    )?;
    Ok(())
}
