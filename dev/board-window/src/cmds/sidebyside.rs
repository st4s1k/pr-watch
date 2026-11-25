// prw-dev run side-by-side <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted mockup, in one
// picture (DESCRIPTION below says it all; it is its --help). Reads the pictures, shoots the page in headless Chrome
// (pictures/chrome.rs), reads the picture's words (pictures/realwords.rs) and writes it. Twin of pictures/sidebyside.ts and
// side-by-side.mjs. The exit: 0 done, 1 stopped with its words, 2 a wrong call (the usage and the error).
use crate::error::{Error, IoAt};
use crate::pictures::chrome::Chrome;
use crate::pictures::neutral::{Neutral, Pair};
use crate::pictures::pngdpi::PngDpi;
use crate::pictures::realwords::RealWords;
use crate::pictures::swifttool::SwiftTool;
use base64::Engine;
use std::path::{Component, Path, PathBuf};

pub const DESCRIPTION: &str = r#"prw-dev run side-by-side <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted
mockup, in one picture, each at its real size with its name above it: "Built" on the left, "Mockup" on the right, each
with its file and its width in CSS px.

A build that changes the look writes this picture to tests/looks/ in its folder, which git ignores: it is never
committed (ship-docs reads the pictures there and refuses one that shows a real word). The maintainer, 2026-10-08: "the styles don't match ... I like the mockup style it's cleaner,
more modern". A picture at 144 dpi counts as a 2x shot (prw-dev run mock), one at 72 dpi or with no dpi as 1x;
--built-scale 2 or --mockup-scale 2 for a 2x shot with no dpi (some older mockups). Shot by headless
Chrome (pictures/chrome.rs): no window.

The mockup is drawn again from its page with neutral names (pictures/neutral.rs): a picture shown to others keeps no real
names (found 2026-10-13). Its page is the .html beside the picture (prw-dev run mock writes both), or
--mockup-page. Give the whole accepted picture; --mockup-clip X,Y,W,H shows a part of it (CSS px). A picture with
no page is refused, unless --as-drawn: you read every word in it and none is a real name.
--redraw W: the first picture is an earlier side-by-side picture. Its built half stays as it is, cut as its name line
"Built · <file> · W px wide" says (--built-name <file> when it is not built.png); the mockup half is drawn again (for
the pictures made before neutral names).
The finished picture's words are read (pictures/realwords.rs: Vision, headless) and it is refused while either half shows a
real word: a team's ticket key, a word of the word lists or the config, a login or name in PR Watch's authors.json;
each is named with its half (found 2026-10-13: 11 built halves shot from real data). --blur-built blurs the built
half's instead, as pictures/neutral.rs blurs a screenshot. The picture is written only once it is shot and checked: a failed
run keeps the old one."#;

pub const USAGE: &str = "usage: side-by-side [-h] --out OUT [--built-scale BUILT_SCALE] [--mockup-scale MOCKUP_SCALE]
                    [--mockup-page MOCKUP_PAGE] [--mockup-clip MOCKUP_CLIP] [--as-drawn] [--redraw W]
                    [--built-name BUILT_NAME] [--blur-built] [--config CONFIG]
                    built mockup";

const OPTIONS: &str = "positional arguments:
  built                 the shot of the part as built; with --redraw, the earlier side-by-side picture
  mockup                the accepted mockup's picture, whole

options:
  -h, --help            show this help message and exit
  --out OUT             the picture to write, e.g. ../pr-watch-work/dev/tests/looks/<item>.png
  --built-scale BUILT_SCALE
                        the built shot's scale, when its dpi does not say it
  --mockup-scale MOCKUP_SCALE
                        the mockup's scale, when its dpi does not say it
  --mockup-page MOCKUP_PAGE
                        the page the mockup was shot from, when it is not beside the picture
  --mockup-clip MOCKUP_CLIP
                        X,Y,W,H in CSS px: the part of the mockup to show
  --as-drawn            the mockup as it is: every word read, no real name
  --redraw W            keep the built half (W px wide) of the first picture
  --built-name BUILT_NAME
                        with --redraw: the file its built half's name names
  --blur-built          blur the real words the built half shows
  --config CONFIG       PR Watch's config, for its real words";

/// What `side-by-side -h` says: the usage, what it does, every option
pub fn help() -> String {
    format!("{USAGE}\n\n{DESCRIPTION}\n\n{OPTIONS}")
}

const PAD: u32 = 24; // CSS px: around the pair
const GAP: u32 = 32; // between the two
const LABEL: u32 = 28; // each name's line
const LETTER: usize = 8; // CSS px: wider than the name's average letter, so it fits on one line
const STYLE: &str = "body { margin: 0; background: #0c0e10; color: #c9cfd1; font: 600 14px/20px -apple-system, system-ui, sans-serif; }
.pair { display: flex; gap: 32px; align-items: flex-start; padding: 24px; }
figure { margin: 0; flex: none; display: flex; flex-direction: column; gap: 8px; }
figcaption { white-space: nowrap; } img { display: block; }"; // GAP and PAD, as CSS
const NO_PAGE: &str = "side-by-side: {mockup} has no page beside it ({page}), so its names cannot be made neutral, and PR Watch
keeps no real names in its tracked files. Give the page it was shot from: --mockup-page
mockups/<folder>/<folder>.html. Or, once you have read every word in it and none is a real name (a ticket
key other than API- or ABC-, a person, the company, a repo): --as-drawn.";
const REAL: &str = "side-by-side: {said}
A word in the built half: shoot the part from the gallery's data, or --blur-built blurs it. A word in the mockup half:
put it in ~/.pr-watch-dev/neutral-words.local.txt (\"real = neutral\"), so it is swapped. Nothing was written.";

type Clip = (u32, u32, u32, u32); // x, y, w, h in CSS px
type Side = (String, u32, u32); // its html, its width, its height with the name line

/// A PNG as figure() and kept() take it: its file, its data in base64, its size in CSS px
pub struct Picture {
    pub file: String,
    pub data: String,
    pub size: (u32, u32),
}

fn picture(file: &str, scale: Option<u32>) -> Result<Picture, Error> {
    let data = std::fs::read(file).at(file)?;
    Ok(Picture {
        file: file.to_string(),
        size: PngDpi::size(&data, file, scale)?,
        data: base64::engine::general_purpose::STANDARD.encode(data),
    })
}

fn last_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or("")
}

/// Python's html.escape
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// The picture at its CSS size, the PNG inside the page; only `part` (x, y, w, h) of it when given
fn shown(data: &str, width: u32, height: u32, part: Option<Clip>) -> String {
    let picture = format!(
        r#"<img src="data:image/png;base64,{data}" style="width:{width}px;height:{height}px"#
    );
    match part {
        None => picture + "\">",
        Some((x, y, w, h)) => format!("<div style=\"width:{w}px;height:{h}px;overflow:hidden\">{picture};margin:-{y}px 0 0 -{x}px\"></div>"),
    }
}

/// A side's width: its picture's, or its name line's when that is wider
fn side_width(name: &str, width: u32) -> u32 {
    width.max((name.chars().count() * LETTER) as u32)
}

/// What a side's name line says beyond its title and file
pub struct Figure<'a> {
    pub named: Option<&'a str>,
    pub clip: Option<Clip>,
    pub note: &'a str,
    pub pairs: &'a [Pair],
}

/// One side: its name line (the file named, the picture's by default, with neutral names), then the picture or its clip; as wide
/// as the wider
pub fn figure(title: &str, picture: &Picture, with: &Figure) -> Result<Side, Error> {
    let (width, height) = picture.size;
    let (x, y, w, h) = with.clip.unwrap_or((0, 0, width, height));
    if w == 0 || h == 0 || x.saturating_add(w) > width || y.saturating_add(h) > height {
        return Err(Error::Refused(format!(
            "--mockup-clip {x},{y},{w},{h} is not inside the mockup ({width} x {height} px)"
        )));
    }
    let file = with
        .named
        .filter(|n| !n.is_empty())
        .unwrap_or(&picture.file);
    let name = format!(
        "{title} · {} · {w} px wide{}",
        Neutral::swap(last_name(file), with.pairs),
        with.note
    );
    let wide = side_width(&name, w);
    Ok((
        format!(
            "<figure style=\"width:{wide}px\"><figcaption>{}</figcaption>{}</figure>",
            escape_html(&name),
            shown(&picture.data, width, height, with.clip)
        ),
        wide,
        LABEL + h,
    ))
}

/// The built half of an earlier side-by-side picture as it is: its name line and its shot, as wide as figure() drew them
pub fn kept(picture: &Picture, width: i64, built_name: &str) -> Result<Side, Error> {
    let (full, high) = picture.size;
    let narrow = u32::try_from(width).unwrap_or(0); // none, or too wide for any picture: refused below
    let wide = side_width(&format!("Built · {built_name} · {width} px wide"), narrow);
    if narrow == 0 || PAD.saturating_add(wide) > full {
        return Err(Error::Refused(format!(
            "--redraw {width}: {} is {full} px wide",
            last_name(&picture.file)
        )));
    }
    let h = high.saturating_sub(2 * PAD);
    Ok((
        format!(
            "<figure style=\"width:{wide}px\">{}</figure>",
            shown(&picture.data, full, high, Some((PAD, PAD, wide, h)))
        ),
        wide,
        h,
    ))
}

/// The page and its size in CSS px
fn sheet(left: &Side, right: &Side) -> Side {
    (
        format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><title>side by side</title><style>{STYLE}</style></head><body><div class=\"pair\">{}{}</div></body></html>",
            left.0, right.0
        ),
        PAD * 2 + GAP + left.1 + right.1,
        PAD * 2 + left.2.max(right.2),
    )
}

/// Python's urllib.parse.quote: / kept
fn quote(path: &str) -> String {
    path.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"/_.-~".contains(&b) {
            out.push(b as char)
        } else {
            out += &format!("%{b:02X}")
        }
        out
    })
}

/// The mockup's page made neutral, with a <base> to its own folder (`folder`: absolute), so its files load
fn with_base(text: &str, folder: &str) -> String {
    let base = format!("<base href=\"file://{}/\">", quote(folder));
    match regex::Regex::new(r"(?i)<head\b[^>]*>").unwrap().find(text) {
        Some(head) => format!("{}{base}{}", &text[..head.end()], &text[head.end()..]),
        None => base + text,
    }
}

/// Where the halves meet, in the picture's device px: halfway across the gap
fn edge_of(device_width: u32, built_width: u32, width: u32) -> f64 {
    (PAD as f64 + built_width as f64 + GAP as f64 / 2.0) * device_width as f64 / width as f64
}

fn clip_of(text: &str) -> Result<Option<Clip>, Error> {
    if text.is_empty() {
        return Ok(None);
    }
    let parts: Vec<Option<u32>> = text
        .split(',')
        .map(|p| p.trim())
        .map(|p| {
            if p.bytes().all(|b| b.is_ascii_digit()) {
                p.parse().ok()
            } else {
                None
            }
        })
        .collect();
    match parts[..] {
        [Some(x), Some(y), Some(w), Some(h)] => Ok(Some((x, y, w, h))),
        _ => Err(Error::Refused(format!(
            "--mockup-clip {text}: give X,Y,W,H in CSS px, e.g. 0,60,750,1400"
        ))),
    }
}

/// The arguments of one call
#[derive(Default)]
pub struct Options {
    pub built: String,
    pub mockup: String,
    pub out: String,
    pub built_scale: Option<u32>,
    pub mockup_scale: Option<u32>,
    pub mockup_page: String,
    pub mockup_clip: String,
    pub as_drawn: bool,
    pub redraw: Option<i64>,
    pub built_name: String,
    pub blur_built: bool,
    pub config: String,
    pub help: bool,
}

/// A wrong call: the usage and the error
fn wrong(why: String) -> Error {
    Error::Usage(format!("{USAGE}\nside-by-side: error: {why}"))
}

/// A whole number, as argparse's int reads it: an optional sign, digits, spaces round it
fn integer(flag: &str, value: &str) -> Result<i64, Error> {
    let text = value.trim();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let ok = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    text.parse()
        .ok()
        .filter(|_| ok)
        .ok_or_else(|| wrong(format!("argument {flag}: invalid int value: '{value}'")))
}

/// A scale: a whole number that is not below 0
fn scale(flag: &str, value: &str) -> Result<u32, Error> {
    u32::try_from(integer(flag, value)?)
        .map_err(|_| wrong(format!("argument {flag}: invalid int value: '{value}'")))
}

/// The arguments as argparse read them; a wrong call is an error with the usage (`config`: the config's default)
pub fn parse(args: &[String], config: &str) -> Result<Options, Error> {
    let mut o = Options {
        built_name: "built.png".to_string(),
        config: config.to_string(),
        ..Options::default()
    };
    let (mut given, mut out, mut at): (Vec<&str>, bool, usize) = (Vec::new(), false, 0);
    while at < args.len() {
        let arg = args[at].as_str();
        at += 1;
        let cut = if arg.starts_with("--") {
            arg.find('=')
        } else {
            None
        }; // --out=<file> as --out <file>
        let (flag, inline) = cut.map_or((arg, None), |c| (&arg[..c], Some(&arg[c + 1..])));
        match (flag, inline) {
            ("--as-drawn", None) => o.as_drawn = true,
            ("--blur-built", None) => o.blur_built = true,
            ("-h" | "--help", None) => o.help = true,
            (
                "--out" | "--built-scale" | "--mockup-scale" | "--mockup-page" | "--mockup-clip"
                | "--redraw" | "--built-name" | "--config",
                _,
            ) => {
                let value = match inline {
                    Some(v) => v,
                    None => {
                        at += 1;
                        args.get(at - 1).map(String::as_str).ok_or_else(|| {
                            wrong(format!("argument {flag}: expected one argument"))
                        })?
                    }
                };
                match flag {
                    "--out" => (o.out, out) = (value.to_string(), true),
                    "--built-scale" => o.built_scale = Some(scale(flag, value)?),
                    "--mockup-scale" => o.mockup_scale = Some(scale(flag, value)?),
                    "--mockup-page" => o.mockup_page = value.to_string(),
                    "--mockup-clip" => o.mockup_clip = value.to_string(),
                    "--redraw" => o.redraw = Some(integer(flag, value)?),
                    "--built-name" => o.built_name = value.to_string(),
                    _ => o.config = value.to_string(),
                }
            }
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(wrong(format!("unrecognized arguments: {arg}")))
            }
            _ => given.push(arg),
        }
    }
    if o.help {
        return Ok(o);
    }
    let missing: Vec<&str> = ["built", "mockup"]
        .into_iter()
        .skip(given.len())
        .chain((!out).then_some("--out"))
        .collect();
    if !missing.is_empty() {
        return Err(wrong(format!(
            "the following arguments are required: {}",
            missing.join(", ")
        )));
    }
    if given.len() > 2 {
        return Err(wrong(format!(
            "unrecognized arguments: {}",
            given[2..].join(" ")
        )));
    }
    (o.built, o.mockup) = (given[0].to_string(), given[1].to_string());
    Ok(o)
}

type Shoot<'a> = &'a dyn Fn(&Path, &Path, u32, u32) -> Result<(), Error>;
type Swift<'a> = &'a dyn Fn(&str, &[String], &str) -> Result<String, Error>;

/// What the run reaches outside itself: the real words (neutral.rs's pairs), headless Chrome and the Swift tools; the tests give their own
pub struct World<'a> {
    pub pairs: Vec<Pair>,
    pub shoot: Shoot<'a>,
    pub swift: Swift<'a>,
}

/// Node's path.resolve: absolute, `..` and `.` gone
fn resolve(path: &str) -> PathBuf {
    let whole = std::env::current_dir().unwrap_or_default().join(path);
    whole.components().fold(PathBuf::new(), |mut out, c| {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
        out
    })
}

/// Shoots the mockup's page again into `shot`, at the mockup's size, with neutral names (neutral.rs)
fn neutral_copy(a: &Options, page: &str, w: &World, shot: &Path) -> Result<(), Error> {
    let (width, height) = picture(&a.mockup, a.mockup_scale)?.size;
    let html = std::fs::read_to_string(page).at(page)?;
    let folder = resolve(page)
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let text = with_base(&Neutral::page(&html, &w.pairs), &folder); // its own files
    let file = PathBuf::from(format!("{}.html", shot.display()));
    std::fs::write(&file, text).at(file.display().to_string())?;
    (w.shoot)(&file, shot, width, height)
}

/// Stops the run while the shot picture shows a real word; `blur`: the built half's are blurred first. The halves meet halfway
/// across the gap, in the picture's device px
fn checked(png: &Path, built_width: u32, width: u32, w: &World, blur: bool) -> Result<(), Error> {
    let device = picture(&png.to_string_lossy(), Some(1))?.size.0;
    let shown = RealWords::check(w.swift, png, &w.pairs, Some(edge_of(device, built_width, width)), blur).map_err(|e| {
        Error::Failed(format!("side-by-side: the picture's words could not be read, so real names cannot be ruled out: {e}. Nothing was written."))
    })?;
    if shown.is_empty() {
        Ok(())
    } else {
        Err(Error::Refused(
            REAL.replace("{said}", &RealWords::said(&shown, "The picture")),
        ))
    }
}

/// The two halves, shot, checked and written to `out` (`temp`: the files beside it that are made on the way)
fn build(
    a: &Options,
    w: &World,
    clip: Option<Clip>,
    page: &str,
    out: &Path,
    temp: &str,
) -> Result<(), Error> {
    let pairs = &w.pairs[..];
    let right = if a.as_drawn {
        figure(
            "Mockup",
            &picture(&a.mockup, a.mockup_scale)?,
            &Figure {
                named: None,
                clip,
                note: "",
                pairs,
            },
        )?
    } else {
        neutral_copy(a, page, w, Path::new(&format!("{temp}.mockup.png")))?;
        figure(
            "Mockup",
            &picture(&format!("{temp}.mockup.png"), None)?,
            &Figure {
                named: Some(&a.mockup),
                clip,
                note: " · names made neutral",
                pairs,
            },
        )?
    };
    let left = match a.redraw.filter(|r| *r != 0) {
        Some(redraw) => kept(&picture(&a.built, None)?, redraw, &a.built_name)?,
        None => figure(
            "Built",
            &picture(&a.built, a.built_scale)?,
            &Figure {
                named: None,
                clip: None,
                note: "",
                pairs,
            },
        )?,
    };
    let (html, width, height) = sheet(&left, &right);
    std::fs::write(format!("{temp}.html"), html).at(format!("{temp}.html"))?;
    (w.shoot)(
        Path::new(&format!("{temp}.html")),
        Path::new(&format!("{temp}.png")),
        width,
        height,
    )?;
    checked(
        Path::new(&format!("{temp}.png")),
        left.1,
        width,
        w,
        a.blur_built,
    )?;
    std::fs::rename(format!("{temp}.png"), out).at(out.display().to_string()) // only now: with --redraw, out is the picture read
}

/// The picture written to its place; its path. A run that stops writes nothing and leaves no file beside it
pub fn draw(a: &Options, w: &World) -> Result<String, Error> {
    let clip = clip_of(&a.mockup_clip)?;
    for file in [&a.built, &a.mockup] {
        picture(file, None)?; // both PNGs, before anything is written
    }
    let page = if a.mockup_page.is_empty() {
        Path::new(&a.mockup)
            .with_extension("html")
            .display()
            .to_string()
    } else {
        a.mockup_page.clone()
    };
    if !a.as_drawn && !Path::new(&page).is_file() {
        return Err(Error::Refused(if a.mockup_page.is_empty() {
            NO_PAGE
                .replace("{mockup}", &a.mockup)
                .replace("{page}", last_name(&page))
        } else {
            format!("side-by-side: --mockup-page {page}: no such file")
        }));
    }
    let out = resolve(&a.out);
    let folder = out.parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&folder).at(folder.display().to_string())?;
    let temp = folder
        .join(format!(
            ".{}",
            out.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        ))
        .display()
        .to_string();
    let done = build(a, w, clip, &page, &out, &temp);
    for made in [
        ".html",
        ".png",
        ".png.blur.png",
        ".mockup.png",
        ".mockup.png.html",
    ] {
        let _ = std::fs::remove_file(format!("{temp}{made}")); // only the picture stays
    }
    done.map(|()| out.display().to_string())
}

/// `side-by-side <built.png> <mockup.png> --out <picture.png>`: the picture's path, or why it was not made
pub fn run(tools: &Path, rest: &[String]) -> Result<String, Error> {
    let options = parse(rest, &Neutral::config(tools).to_string_lossy())?;
    if options.help {
        return Ok(help());
    }
    let swift = |name: &str, args: &[String], given: &str| SwiftTool::run(tools, name, args, given);
    let pairs = Neutral::pairs(tools, Path::new(&options.config))?;
    draw(
        &options,
        &World {
            pairs,
            shoot: &Chrome::shoot,
            swift: &swift,
        },
    )
}
