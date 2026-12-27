use image::codecs::ico::IcoDecoder;
use image::{ImageDecoder, ImageFormat};
use prw_window::icon::AppIcon;
use prw_window::menuicon::{IconLook, Ink, MenuIcon};
use prw_window::window::Window;
use std::io::Cursor;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prw-icon-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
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

    for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255)] {
        assert_eq!(
            px(&icon.rgba, 256, x, y)[3],
            0,
            "corner ({x},{y}) transparent"
        );
    }

    for (x, y) in [(128, 44), (128, 212)] {
        assert_eq!(px(&icon.rgba, 256, x, y)[3], 255, "tile ({x},{y}) opaque");
    }

    let standard = AppIcon::render_rgba(AppIcon::SVG, 256).expect("render standard SVG");
    assert_eq!(px(&standard, 256, 128, 44), [0x1c, 0x63, 0xed, 255]);
    assert_eq!(px(&standard, 256, 102, 165), [255, 255, 255, 255]);
    assert_eq!(px(&standard, 256, 130, 117), [0x1c, 0x63, 0xed, 255]);
    assert_eq!(px(&standard, 256, 157, 91), [0xf5, 0xa5, 0x24, 255]);

    let plus = AppIcon::render_rgba(AppIcon::PLUS_SVG, 256).expect("render plus SVG");
    assert_eq!(px(&plus, 256, 128, 44), [0x6b, 0x3d, 0xf0, 255]);
    assert_eq!(px(&plus, 256, 102, 165), [255, 255, 255, 255]);
    assert_eq!(px(&plus, 256, 130, 117), [0x6b, 0x3d, 0xf0, 255]);
    assert_eq!(px(&plus, 256, 157, 91), [0xf5, 0xa5, 0x24, 255]);
    assert_eq!(px(&plus, 256, 146, 80), [0x6b, 0x3d, 0xf0, 255]);

    for (name, svg) in [("standard", AppIcon::SVG), ("plus", AppIcon::PLUS_SVG)] {
        for side in [16u32, 32, 64] {
            let rgba = AppIcon::render_rgba(svg, side).expect("render icon");
            let side = usize::try_from(side).expect("side fits usize");
            assert_eq!(px(&rgba, side, 0, 0)[3], 0, "{name} {side} px corner");
            assert_eq!(
                px(&rgba, side, side / 2, side / 2)[3],
                255,
                "{name} {side} px center"
            );
        }
    }

    let template = AppIcon::render_rgba(AppIcon::TEMPLATE_SVG, 36).expect("render template SVG");
    assert_eq!(template.len(), 36 * 36 * 4);
    assert_eq!(px(&template, 36, 0, 0)[3], 0, "template corner transparent");
    assert_eq!(
        px(&template, 36, 8, 31),
        [0, 0, 0, 255],
        "template radar P stem is solid black"
    );
    assert_eq!(
        px(&template, 36, 28, 5),
        [0, 0, 0, 255],
        "template ping dot is solid black"
    );
    assert!(
        template
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| c[3] > 0)
            .all(|c| c[0] == 0 && c[1] == 0 && c[2] == 0),
        "every non-transparent template pixel is black"
    );

    let plain_menu = MenuIcon::rgba(&IconLook::default(), Ink::Light, MenuIcon::SIDE)
        .expect("render plain menu icon");
    assert_eq!(px(&plain_menu, 36, 0, 0)[3], 0, "menu corner transparent");
    assert_eq!(px(&plain_menu, 36, 9, 30), [0, 0, 0, 255]);
    assert!(
        plain_menu
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| c[3] > 0)
            .all(|c| c[0] == 0 && c[1] == 0 && c[2] == 0),
        "plain template menu icon is black only"
    );

    let marked = IconLook {
        dot: true,
        ..IconLook::default()
    };
    let light_menu =
        MenuIcon::rgba(&marked, Ink::Light, MenuIcon::SIDE).expect("render light menu icon");
    assert_eq!(px(&light_menu, 36, 9, 30), [255, 255, 255, 255]);
    assert_eq!(px(&light_menu, 36, 27, 6), [0xe6, 0x54, 0x4a, 255]);
    let dark_menu =
        MenuIcon::rgba(&marked, Ink::Dark, MenuIcon::SIDE).expect("render dark menu icon");
    assert_eq!(px(&dark_menu, 36, 9, 30), [0, 0, 0, 255]);
    assert_eq!(px(&dark_menu, 36, 27, 6), [0xe6, 0x54, 0x4a, 255]);
}

fn write_icon(
    path: &std::path::Path,
    size: Option<u32>,
) -> Result<(), prw_window::icon::IconError> {
    let bytes = AppIcon::encode_file(path, size)?;
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

#[test]
fn write_file_produces_valid_png_ico_and_icns() {
    let work = temp_dir("formats");

    let png_default = work.join("default.png");
    write_icon(&png_default, None).expect("write default png");
    let decoded = image::open(&png_default).expect("decode default png");
    assert_eq!((decoded.width(), decoded.height()), (1024, 1024));

    let png_small = work.join("small.png");
    write_icon(&png_small, Some(128)).expect("write 128 px png");
    let decoded_small = image::open(&png_small).expect("decode 128 px png");
    assert_eq!((decoded_small.width(), decoded_small.height()), (128, 128));

    let ico_path = work.join("app.ico");
    write_icon(&ico_path, None).expect("write ico");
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

    let icns_path = work.join("AppIcon.icns");
    write_icon(&icns_path, None).expect("write icns");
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
        let out = std::process::Command::new("iconutil")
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

    assert!(write_icon(&work.join("icon.bmp"), None).is_err());
    assert!(write_icon(&work.join("icon"), None).is_err());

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

#[cfg(not(feature = "plus"))]
#[test]
fn standard_window_icon_matches_standard_svg() {
    let icon = AppIcon::window_icon();
    let standard = AppIcon::render_rgba(AppIcon::SVG, 256).unwrap();
    assert_eq!(icon.rgba, standard);
}

#[cfg(feature = "plus")]
#[test]
fn plus_window_icon_matches_plus_svg() {
    let icon = AppIcon::window_icon();
    let plus = AppIcon::render_rgba(AppIcon::PLUS_SVG, 256).unwrap();
    let standard = AppIcon::render_rgba(AppIcon::SVG, 256).unwrap();
    assert_eq!(icon.rgba, plus);
    assert_ne!(icon.rgba, standard);
}

fn assert_outer_margin_transparent(svg: &str, name: &str) {
    let rgba = AppIcon::render_rgba(svg, 256).expect("render icon");
    for (x, y) in [(128usize, 12usize), (128, 244), (12, 128), (244, 128)] {
        assert_eq!(rgba[(y * 256 + x) * 4 + 3], 0, "{name} margin ({x},{y})");
    }
}

#[test]
fn app_icons_keep_the_macos_dock_outer_margin() {
    assert_outer_margin_transparent(AppIcon::SVG, "standard");
    assert_outer_margin_transparent(AppIcon::PLUS_SVG, "plus");
}

#[test]
fn windows_ico_and_linux_png_drop_macos_dock_padding() {
    let png_bytes = AppIcon::encode_png(256).expect("encode png");
    let png = image::load_from_memory_with_format(&png_bytes, ImageFormat::Png)
        .expect("decode png")
        .to_rgba8();
    assert_eq!(png.get_pixel(0, 0)[3], 0, "png corner stays transparent");
    for (x, y) in [(128, 12), (128, 244), (12, 128), (244, 128)] {
        assert_eq!(
            png.get_pixel(x, y)[3],
            255,
            "png fills outer edge ({x},{y}) without macOS Dock margin"
        );
    }

    let ico_bytes = AppIcon::encode_ico().expect("encode ico");
    let ico = image::load_from_memory_with_format(&ico_bytes, ImageFormat::Ico)
        .expect("decode ico")
        .to_rgba8();
    assert_eq!(ico.dimensions(), (256, 256));
    assert_eq!(ico.get_pixel(0, 0)[3], 0, "ico corner stays transparent");
    assert_eq!(
        ico.get_pixel(128, 12)[3],
        255,
        "ico fills outer edge without macOS Dock margin"
    );

    let icns_bytes = AppIcon::encode_icns().expect("encode icns");
    let mut pos = 8;
    let mut checked_ic08 = false;
    while pos < icns_bytes.len() {
        let tag = &icns_bytes[pos..pos + 4];
        let len = u32::from_be_bytes(icns_bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if tag == b"ic08" {
            let chunk = image::load_from_memory_with_format(
                &icns_bytes[pos + 8..pos + len],
                ImageFormat::Png,
            )
            .expect("decode ic08")
            .to_rgba8();
            assert_eq!(
                chunk.get_pixel(128, 12)[3],
                0,
                "icns keeps macOS Dock outer margin"
            );
            checked_ic08 = true;
        }
        pos += len;
    }
    assert!(checked_ic08, "icns contains 256 px ic08 chunk");
}
