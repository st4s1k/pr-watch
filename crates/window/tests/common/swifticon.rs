// Today's menu-bar icon, drawn by `app/Icon.swift` itself: the test compiles that file with a small driver and reads back the
// pictures it writes. macOS only, as the Swift file is.
#![cfg(target_os = "macos")]
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What the driver draws: a name, then its badge, dot and grey as `menuBarIcon` takes them.
pub const LOOKS: [(&str, &str); 6] = [
    ("plain", "nil, false, false"),
    ("off", ".off, false, false"),
    ("dot", "nil, true, false"),
    ("both", ".off, true, false"),
    ("off-grey", ".off, false, true"),
    ("dot-grey", "nil, true, true"),
];

/// Pixels on a side: four times the icon's 18 points.
pub const SIDE: u32 = 72;

const DRIVER: &str = r#"import AppKit
NSApplication.shared.appearance = NSAppearance(named: .aqua)
let side = 72
func draw(_ path: String, _ badge: MenuBadge?, _ dot: Bool, _ grey: Bool) {
    guard let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
                                        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                                        bytesPerRow: 0, bitsPerPixel: 0) else { exit(1) }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSAppearance.current = NSAppearance(named: .aqua)    // a light menu bar: its text is black
    menuBarIcon(badge: badge, dot: dot, grey: grey).draw(in: NSRect(x: 0, y: 0, width: side, height: side))
    NSGraphicsContext.restoreGraphicsState()
    guard let png = bitmap.representation(using: .png, properties: [:]),
          (try? png.write(to: URL(fileURLWithPath: path))) != nil else { exit(1) }
}
let folder = CommandLine.arguments[1]
"#;

/// Compiles `app/Icon.swift` with a driver and draws each look in `work`; the pictures by name.
pub fn draw(work: &Path) -> Vec<(&'static str, RgbaImage)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut driver = String::from(DRIVER);
    for (name, args) in LOOKS {
        driver.push_str(&format!("draw(folder + \"/{name}.png\", {args})\n"));
    }
    let main = work.join("main.swift");
    let bin = work.join("draw-menu-icon");
    std::fs::write(&main, driver).expect("write the swift driver");
    let compile = Command::new("swiftc")
        .args(["-O", "-swift-version", "5", "-o"])
        .arg(&bin)
        .arg(repo.join("app/Icon.swift"))
        .arg(&main)
        .output()
        .expect("run swiftc");
    assert!(
        compile.status.success(),
        "swiftc failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&bin)
        .arg(work)
        .output()
        .expect("run draw-menu-icon");
    assert!(
        run.status.success(),
        "draw-menu-icon failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    LOOKS
        .iter()
        .map(|(name, _)| {
            let png: PathBuf = work.join(format!("{name}.png"));
            (
                *name,
                image::open(&png).expect("decode a swift icon").to_rgba8(),
            )
        })
        .collect()
}
