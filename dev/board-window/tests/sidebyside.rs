use fancy_regex::Regex;
use num_traits::ToPrimitive;
use prw_dev::cmds::sidebyside::{draw, parse, World};
use prw_dev::error::Error;
use prw_dev::pictures::neutral::{Neutral, Pair};
use prw_dev::pictures::pngdpi::PngDpi;
use prw_dev::pictures::realwords::RealWords;
use serde_json::json;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn letters(text: &str) -> f64 {
    text.chars().count().to_f64().unwrap_or_default()
}

fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sidebyside-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn png(width: u32, height: u32, dpi: bool) -> Vec<u8> {
    let mut data = Vec::new();
    let img = image::RgbImage::new(width, height);
    img.write_to(
        &mut std::io::Cursor::new(&mut data),
        image::ImageFormat::Png,
    )
    .unwrap();
    if dpi {
        PngDpi::with_dpi(&data, 144)
    } else {
        data
    }
}

struct Made {
    lines: RefCell<Vec<(String, f64, f64)>>,
    blurred: RefCell<Vec<String>>,
}

impl Made {
    fn new(rows: &[(&str, f64, f64)]) -> Made {
        let lines = rows
            .iter()
            .chain([("Mockup ·", 612.0, 48.0)].iter())
            .map(|(t, x, y)| (t.to_string(), *x, *y))
            .collect();
        Made {
            lines: RefCell::new(lines),
            blurred: RefCell::new(Vec::new()),
        }
    }

    fn swift(&self, name: &str, args: &[String], given: &str) -> Result<String, Error> {
        if name == "blurboxes" {
            self.blurred.borrow_mut().push(args[1..].join(" "));
            let boxes: Vec<Vec<f64>> = args[1..]
                .iter()
                .map(|b| b.split(',').map(|n| n.parse().unwrap()).collect())
                .collect();
            self.lines.borrow_mut().retain(|(t, x, y)| {
                let width = 10.0 * letters(t);
                !boxes.iter().any(|b| {
                    *x < b[0] + b[2] && b[0] < x + width && *y < b[1] + b[3] && b[1] < y + 20.0
                })
            });
            return Ok(String::new());
        }
        let pattern = Regex::new(given.trim()).map_err(|e| Error::Failed(e.to_string()))?;
        let mut out = String::new();
        for (text, x, y) in self.lines.borrow().iter() {
            for m in pattern.find_iter(text) {
                let m = m.unwrap();
                let at = letters(&text[..m.start()]);
                let word = json!({"word": m.as_str(), "x": x + 10.0 * at, "y": y, "w": 10.0 * letters(m.as_str()), "h": 20});
                let _ = writeln!(out, "{word}");
            }
        }
        Ok(out)
    }
}

fn shoot(fail: &'static str) -> impl Fn(&Path, &Path, u32, u32) -> Result<(), Error> {
    move |html, out, w, h| {
        if html.file_name().unwrap().to_str().unwrap() == fail {
            return Err(Error::Failed("no screenshot written".to_string()));
        }
        fs::write(out, png(2 * w, 2 * h, false)).unwrap();
        Ok(())
    }
}

struct World1 {
    dir: PathBuf,
    out: PathBuf,
}

fn world(name: &str) -> World1 {
    let dir = folder(name);
    fs::write(dir.join("built.png"), png(200, 100, false)).unwrap();
    fs::write(dir.join("mock.png"), png(400, 160, true)).unwrap();
    fs::write(
        dir.join("mock.html"),
        "<html><head></head><body>XYZ-3937 by jdoe · Bruno</body></html>",
    )
    .unwrap();
    let out = dir.join("repo/tests/looks/item.png");
    World1 { dir, out }
}

fn call(
    w: &World1,
    built: &Path,
    extra: &[&str],
    made: &Made,
    fail: &'static str,
) -> Result<String, Error> {
    let mut args: Vec<String> = [
        built.to_str().unwrap(),
        w.dir.join("mock.png").to_str().unwrap(),
        "--out",
        w.out.to_str().unwrap(),
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    args.extend(extra.iter().map(std::string::ToString::to_string));
    let options = parse(&args, "").unwrap();
    let swift = |name: &str, args: &[String], given: &str| made.swift(name, args, given);
    let shot = shoot(fail);
    draw(
        &options,
        &World {
            pairs: vec![Pair {
                real: "Bruno".to_string(),
                neutral: "Lena".to_string(),
            }],
            shoot: &shot,
            swift: &swift,
        },
    )
}

fn looks(w: &World1) -> Vec<String> {
    let dir = w.out.parent().unwrap();
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn a_built_half_with_a_teams_key_is_refused_and_blur_built_blurs_it() {
    let w = world("refuse");
    let made = Made::new(&[
        ("waits for XYZ-1", 100.0, 160.0),
        ("API-1 by dora-ivy", 640.0, 160.0),
    ]);
    let built = w.dir.join("built.png");
    let refused = call(&w, &built, &[], &made, "").unwrap_err().to_string();
    assert!(
        refused.contains("side-by-side: The picture still shows real words, and PR Watch's tracked files keep none:\n  XYZ-1, in the built half\nA word in the built half"),
        "{refused}"
    );
    assert_eq!(looks(&w), Vec::<String>::new());
    let done = call(&w, &built, &["--blur-built"], &made, "").unwrap();
    assert_eq!(done, w.out.to_str().unwrap());
    assert_eq!(*made.blurred.borrow(), vec!["200,160,50,20".to_string()]);
    assert_eq!(looks(&w), vec!["item.png".to_string()]);
}

#[test]
fn a_failed_shot_keeps_the_earlier_picture_and_leaves_no_files() {
    let w = world("failed");
    fs::create_dir_all(w.out.parent().unwrap()).unwrap();
    let before = png(1200, 400, true);
    fs::write(&w.out, &before).unwrap();
    let made = Made::new(&[]);
    for fail in [".item.png.html", ".item.png.mockup.png.html"] {
        let err = call(&w, &w.out, &["--redraw", "300"], &made, fail)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no screenshot written"), "{fail}: {err}");
        assert_eq!(fs::read(&w.out).unwrap(), before, "{fail}");
        assert_eq!(looks(&w), vec!["item.png".to_string()], "{fail}");
    }
}

#[test]
fn swap_and_pattern_catch_a_real_word_whole_or_as_a_camelcase_part() {
    let pairs = vec![
        Pair {
            real: "invoice".to_string(),
            neutral: "Ledger".to_string(),
        },
        Pair {
            real: "orders".to_string(),
            neutral: "Jobs".to_string(),
        },
    ];
    assert_eq!(
        Neutral::swap(
            "nxtInvoice InvoiceGradingConfig.java borders XYZ-12 API-3",
            &pairs
        ),
        "nxtLedger LedgerGradingConfig.java borders API-12 API-3"
    );
    let found = Regex::new(&RealWords::pattern(&pairs)).unwrap();
    assert!(found.is_match("XYZ-4672").unwrap());
    assert!(found.is_match("Invoice").unwrap());
    assert!(!found.is_match("API-1 borders").unwrap());
}
