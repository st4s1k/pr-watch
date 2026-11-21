#![allow(clippy::disallowed_methods)]
// Tests for PR Watch's SVG app icon, template glyph, encoded icon files, and window options.
use image::codecs::ico::IcoDecoder;
use image::{ImageDecoder, ImageFormat};
use prw_window::icon::AppIcon;
use prw_window::window::Window;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prw-icon-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[cfg(target_os = "macos")]
fn render_swift_icon(work: &Path) -> image::RgbaImage {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let icon_swift = repo.join("app/Icon.swift");
    let driver = work.join("main.swift");
    let bin = work.join("draw-icon");
    let png = work.join("swift-icon.png");
    std::fs::write(
        &driver,
        "import Foundation\nexit(writeIcon(to: CommandLine.arguments[1]))\n",
    )
    .expect("write swift driver");
    let compile = Command::new("swiftc")
        .args(["-O", "-swift-version", "5", "-o"])
        .arg(&bin)
        .arg(&icon_swift)
        .arg(&driver)
        .output()
        .expect("run swiftc");
    assert!(
        compile.status.success(),
        "swiftc failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&bin)
        .arg(&png)
        .output()
        .expect("run draw-icon");
    assert!(
        run.status.success(),
        "draw-icon failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    image::open(&png).expect("decode swift icon").to_rgba8()
}

#[cfg(target_os = "macos")]
#[test]
fn svg_icon_matches_swift_icon_within_tolerance() {
    let work = temp_dir("swift-compare");
    let swift = render_swift_icon(&work);
    assert_eq!(swift.dimensions(), (1024, 1024));

    let svg = AppIcon::render_rgba(AppIcon::SVG, 1024).expect("render SVG icon at 1024 px");
    assert_eq!(svg.len(), 1024 * 1024 * 4);

    let swift_bytes = swift.as_raw();
    let total_pixels = (1024 * 1024) as f64;
    let mut channel_diff_sum: u64 = 0;
    let mut outlier_pixels: usize = 0;
    for (a, b) in swift_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .zip(svg.as_chunks::<4>().0)
    {
        let mut max_diff = 0u8;
        for c in 0..4 {
            let diff = a[c].abs_diff(b[c]);
            channel_diff_sum += u64::from(diff);
            max_diff = max_diff.max(diff);
        }
        if max_diff > 16 {
            outlier_pixels += 1;
        }
    }
    let mean_channel_diff = channel_diff_sum as f64 / (total_pixels * 4.0);
    let outlier_ratio = outlier_pixels as f64 / total_pixels;
    assert!(
        mean_channel_diff < 2.0,
        "SVG icon drifted from app/Icon.swift: mean channel diff {mean_channel_diff:.3} (expected < 2.0)"
    );
    assert!(
        outlier_ratio < 0.005,
        "SVG icon had too many mismatched pixels vs app/Icon.swift: {outlier_pixels} ({:.3}%, expected < 0.5%)",
        outlier_ratio * 100.0
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn window_icon_and_template_svg_render_expected_pixels() {
    let icon = AppIcon::window_icon();
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);

    let px = |buf: &[u8], side: usize, x: usize, y: usize| -> [u8; 4] {
        let i = (y * side + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };

    // Corners outside the rounded square are transparent.
    for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255)] {
        assert_eq!(
            px(&icon.rgba, 256, x, y)[3],
            0,
            "corner ({x},{y}) transparent"
        );
    }

    // Top of the tile is blue (#1C63ED), bottom is teal (#0DA6A3).
    let top = px(&icon.rgba, 256, 128, 36);
    assert_eq!(top[3], 255, "top of tile opaque");
    assert!(top[2] > 200 && top[0] < 60, "top of tile is blue: {top:?}");

    let bottom = px(&icon.rgba, 256, 128, 220);
    assert_eq!(bottom[3], 255, "bottom of tile opaque");
    assert!(
        bottom[1] > 140 && bottom[2] > 140 && bottom[0] < 40,
        "bottom of tile is teal: {bottom:?}"
    );

    // Left vertical stem of the white pull-request glyph (x=39.44%, y=50%).
    let stem = px(&icon.rgba, 256, 101, 128);
    assert!(
        stem[0] > 240 && stem[1] > 240 && stem[2] > 240 && stem[3] == 255,
        "glyph stem is opaque white: {stem:?}"
    );

    // Template SVG draws black glyph on transparent background.
    let template = AppIcon::render_rgba(AppIcon::TEMPLATE_SVG, 36).expect("render template SVG");
    assert_eq!(template.len(), 36 * 36 * 4);
    assert_eq!(px(&template, 36, 0, 0)[3], 0, "template corner transparent");
    let t_stem = px(&template, 36, 11, 18);
    assert_eq!(t_stem, [0, 0, 0, 255], "template glyph stem is solid black");
    assert!(
        template
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| c[3] > 0)
            .all(|c| c[0] == 0 && c[1] == 0 && c[2] == 0),
        "every non-transparent template pixel is black"
    );
}

#[test]
fn write_file_produces_valid_png_ico_and_icns() {
    let work = temp_dir("formats");

    // Default PNG (1024 px) and custom PNG (128 px).
    let png_default = work.join("default.png");
    AppIcon::write_file(&png_default, None).expect("write default png");
    let decoded = image::open(&png_default).expect("decode default png");
    assert_eq!((decoded.width(), decoded.height()), (1024, 1024));

    let png_small = work.join("small.png");
    AppIcon::write_file(&png_small, Some(128)).expect("write 128 px png");
    let decoded_small = image::open(&png_small).expect("decode 128 px png");
    assert_eq!((decoded_small.width(), decoded_small.height()), (128, 128));

    // Multi-size ICO (16, 32, 48, 256 px).
    let ico_path = work.join("app.ico");
    AppIcon::write_file(&ico_path, None).expect("write ico");
    let ico_bytes = std::fs::read(&ico_path).expect("read ico");
    let decoder = IcoDecoder::new(Cursor::new(&ico_bytes)).expect("decode ico");
    assert_eq!(decoder.dimensions(), (256, 256));
    let count = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]);
    assert_eq!(count, 4, "ico holds 4 sizes");
    let mut ico_sizes = Vec::new();
    for i in 0..usize::from(count) {
        let off = 6 + i * 16;
        let w = match ico_bytes[off] {
            0 => 256u32,
            n => u32::from(n),
        };
        let h = match ico_bytes[off + 1] {
            0 => 256u32,
            n => u32::from(n),
        };
        assert_eq!(w, h, "ico entry is square");
        ico_sizes.push(w);
    }
    assert_eq!(ico_sizes, vec![16, 32, 48, 256]);

    // ICNS with all 10 PNG chunks.
    let icns_path = work.join("AppIcon.icns");
    AppIcon::write_file(&icns_path, None).expect("write icns");
    let icns_bytes = std::fs::read(&icns_path).expect("read icns");
    assert_eq!(&icns_bytes[..4], b"icns");
    let total_len = u32::from_be_bytes(icns_bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(total_len, icns_bytes.len());

    let expected_chunks: [(&[u8; 4], u32); 10] = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
        (b"ic10", 1024),
    ];
    let mut pos = 8;
    let mut found = Vec::new();
    while pos < icns_bytes.len() {
        let tag: [u8; 4] = icns_bytes[pos..pos + 4].try_into().unwrap();
        let len = u32::from_be_bytes(icns_bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let payload = &icns_bytes[pos + 8..pos + len];
        let img = image::load_from_memory_with_format(payload, ImageFormat::Png)
            .expect("icns chunk is valid png");
        assert_eq!(img.width(), img.height());
        found.push((tag, img.width()));
        pos += len;
    }
    assert_eq!(pos, icns_bytes.len());
    let expected: Vec<([u8; 4], u32)> = expected_chunks.iter().map(|(t, s)| (**t, *s)).collect();
    assert_eq!(found, expected);

    #[cfg(target_os = "macos")]
    {
        let iconset = work.join("AppIcon.iconset");
        let out = Command::new("iconutil")
            .args(["-c", "iconset"])
            .arg(&icns_path)
            .arg("-o")
            .arg(&iconset)
            .output()
            .expect("run iconutil");
        assert!(
            out.status.success(),
            "iconutil rejected AppIcon.icns: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        for name in [
            "icon_16x16.png",
            "icon_16x16@2x.png",
            "icon_32x32.png",
            "icon_32x32@2x.png",
            "icon_128x128.png",
            "icon_128x128@2x.png",
            "icon_256x256.png",
            "icon_256x256@2x.png",
            "icon_512x512.png",
            "icon_512x512@2x.png",
        ] {
            assert!(iconset.join(name).is_file(), "iconutil extracted {name}");
        }
    }

    // Unknown extension is refused.
    assert!(AppIcon::write_file(&work.join("icon.bmp"), None).is_err());
    assert!(AppIcon::write_file(&work.join("icon"), None).is_err());

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn window_options_attach_app_icon() {
    let options = Window::options();
    let icon = options
        .viewport
        .icon
        .expect("window options attach app icon");
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
}
