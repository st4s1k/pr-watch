// The app icon and menu-bar template glyph, rendered from the bundled SVGs via resvg.
use eframe::egui;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

/// Apple ICNS PNG chunk types and their pixel sizes, in standard iconset order.
const ICNS_CHUNKS: [([u8; 4], u32); 10] = [
    (*b"icp4", 16),
    (*b"icp5", 32),
    (*b"ic11", 32),
    (*b"ic12", 64),
    (*b"ic07", 128),
    (*b"ic13", 256),
    (*b"ic08", 256),
    (*b"ic14", 512),
    (*b"ic09", 512),
    (*b"ic10", 1024),
];

/// Windows ICO frame sizes in pixels.
const ICO_SIZES: [u32; 4] = [16, 32, 48, 256];

/// Default side length in pixels for `.png` output and `egui::IconData`.
const DEFAULT_PNG_SIZE: u32 = 1024;
const WINDOW_ICON_SIZE: u32 = 256;

/// Why rendering or writing an app icon file failed.
#[derive(Debug)]
pub enum IconError {
    InvalidSize(u32),
    Svg(resvg::usvg::Error),
    Encode(image::ImageError),
    Io(std::io::Error),
    UnsupportedFormat(String),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize(size) => write!(f, "icon size must be positive, got {size}"),
            Self::Svg(err) => write!(f, "could not parse icon SVG: {err}"),
            Self::Encode(err) => write!(f, "could not encode icon image: {err}"),
            Self::Io(err) => write!(f, "could not write icon file: {err}"),
            Self::UnsupportedFormat(ext) if ext.is_empty() => {
                f.write_str("missing icon file extension; use .icns, .ico, or .png")
            }
            Self::UnsupportedFormat(ext) => {
                write!(
                    f,
                    "unsupported icon format `.{ext}`; use .icns, .ico, or .png"
                )
            }
        }
    }
}

impl std::error::Error for IconError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Svg(err) => Some(err),
            Self::Encode(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::InvalidSize(_) | Self::UnsupportedFormat(_) => None,
        }
    }
}

impl From<resvg::usvg::Error> for IconError {
    fn from(err: resvg::usvg::Error) -> Self {
        Self::Svg(err)
    }
}

impl From<image::ImageError> for IconError {
    fn from(err: image::ImageError) -> Self {
        Self::Encode(err)
    }
}

impl From<std::io::Error> for IconError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Renders PR Watch's app icon and menu-bar template glyph from the bundled SVGs.
pub struct AppIcon;

impl AppIcon {
    /// The app icon SVG: white pull-request glyph on a blue-to-teal rounded square.
    pub const SVG: &str = include_str!("../assets/icon.svg");
    /// The menu-bar template SVG: black pull-request glyph alone.
    pub const TEMPLATE_SVG: &str = include_str!("../assets/icon-template.svg");

    /// Renders `svg` at `size x size` pixels and returns straight (non-premultiplied) RGBA bytes.
    pub fn render_rgba(svg: &str, size: u32) -> Result<Vec<u8>, IconError> {
        if size == 0 {
            return Err(IconError::InvalidSize(size));
        }
        let tree = Tree::from_str(svg, &Options::default())?;
        let mut pixmap = Pixmap::new(size, size).ok_or(IconError::InvalidSize(size))?;
        let tree_size = tree.size();
        let transform = Transform::from_scale(
            size as f32 / tree_size.width(),
            size as f32 / tree_size.height(),
        );
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        // tiny_skia stores premultiplied RGBA; demultiply so edges keep true colour in PNG/ICO/IconData.
        let mut rgba = Vec::with_capacity(pixmap.data().len());
        for pixel in pixmap.pixels() {
            if pixel.alpha() == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let c = pixel.demultiply();
                rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
            }
        }
        Ok(rgba)
    }

    /// Renders `svg` at `size x size` pixels as an encoded PNG byte buffer.
    pub fn render_png(svg: &str, size: u32) -> Result<Vec<u8>, IconError> {
        let rgba = Self::render_rgba(svg, size)?;
        let mut out = Vec::new();
        PngEncoder::new(&mut out).write_image(&rgba, size, size, ExtendedColorType::Rgba8)?;
        Ok(out)
    }

    /// The eframe window icon, rendered from `Self::SVG` at 256 px.
    pub fn window_icon() -> egui::IconData {
        let rgba =
            Self::render_rgba(Self::SVG, WINDOW_ICON_SIZE).expect("bundled app icon SVG renders");
        egui::IconData {
            rgba,
            width: WINDOW_ICON_SIZE,
            height: WINDOW_ICON_SIZE,
        }
    }

    /// Writes `Self::SVG` as a `size x size` PNG file at `path`.
    pub fn write_png(path: &Path, size: u32) -> Result<(), IconError> {
        let png = Self::render_png(Self::SVG, size)?;
        Self::save_bytes(path, &png)
    }

    /// Writes `Self::SVG` as a macOS `.icns` file containing PNG chunks for every iconset size.
    pub fn write_icns(path: &Path) -> Result<(), IconError> {
        let mut rendered: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
        for (_, size) in ICNS_CHUNKS {
            if let Entry::Vacant(slot) = rendered.entry(size) {
                slot.insert(Self::render_png(Self::SVG, size)?);
            }
        }
        let body_len: usize = ICNS_CHUNKS
            .iter()
            .map(|(_, size)| 8 + rendered[size].len())
            .sum();
        let total_len = 8 + body_len;
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(b"icns");
        out.extend_from_slice(&(total_len as u32).to_be_bytes());
        for (tag, size) in ICNS_CHUNKS {
            let png = &rendered[&size];
            out.extend_from_slice(&tag);
            out.extend_from_slice(&((8 + png.len()) as u32).to_be_bytes());
            out.extend_from_slice(png);
        }
        Self::save_bytes(path, &out)
    }

    /// Writes `Self::SVG` as a multi-size `.ico` file (16, 32, 48, and 256 px).
    pub fn write_ico(path: &Path) -> Result<(), IconError> {
        let mut frames = Vec::with_capacity(ICO_SIZES.len());
        for size in ICO_SIZES {
            let png = Self::render_png(Self::SVG, size)?;
            frames.push(IcoFrame::with_encoded(
                png,
                size,
                size,
                ExtendedColorType::Rgba8,
            )?);
        }
        let mut out = Vec::new();
        IcoEncoder::new(&mut out).encode_images(&frames)?;
        Self::save_bytes(path, &out)
    }

    /// Writes `Self::SVG` to `path`, choosing `.icns`, `.ico`, or `.png` (default 1024 px) from its extension.
    pub fn write_file(path: &Path, size: Option<u32>) -> Result<(), IconError> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if ext.eq_ignore_ascii_case("icns") {
            Self::write_icns(path)
        } else if ext.eq_ignore_ascii_case("ico") {
            Self::write_ico(path)
        } else if ext.eq_ignore_ascii_case("png") {
            Self::write_png(path, size.unwrap_or(DEFAULT_PNG_SIZE))
        } else {
            Err(IconError::UnsupportedFormat(ext.to_string()))
        }
    }

    fn save_bytes(path: &Path, bytes: &[u8]) -> Result<(), IconError> {
        if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, bytes)?;
        Ok(())
    }
}
