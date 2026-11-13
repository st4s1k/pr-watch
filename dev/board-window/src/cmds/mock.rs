// prw-dev run mock <folder>: shoots a mockup sheet with the dashboard's real styles.
// The style lists and the joining are the serve crate's own files, included here, not copied: a style file added to a list
// reaches every mockup by itself.
use crate::pictures::chrome;
use crate::Error;
use std::path::Path;

#[allow(dead_code)]
#[path = "../../../../crates/features/serve/src/files.rs"]
mod files;
#[allow(dead_code)]
#[path = "../../../../crates/features/serve/src/sheet.rs"]
mod sheet;
use sheet::Sheet;

pub const DESCRIPTION: &str = r#"prw-dev run mock <folder> [--theme springnight] [--width 2280] [--height 1100] [--no-open] [--plain]
Shoots a mockup sheet with the dashboard's real styles and prints the PNG's path. <folder> holds body.html and, if wanted,
extra.css; <folder>/<name>.html and <name>.png are written (<name> = the folder's name), the PNG at 144 dpi. The styles are
the page's own (the serve crate's lists: tokens, buttons, common, every part, and the My tickets parts from LATER).
In body.html %SPIN%, %ROBOT% and %CHECK% become the page's icons, %CARET% a › that turns when its card has class "open",
%POWER% a power icon. --plain: only body.html and extra.css, no dashboard styles. --no-open: do not open the picture.
--repo DIR: another clone (its dashboard/ is read). Shot by headless Chrome (pictures/chrome.rs): no window."#;

const CARET: &str = r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 3.5 10.5 8 6 12.5"/></svg>"#;
const POWER: &str = r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M8 1.8v6"/><path d="M4.6 4a5.2 5.2 0 1 0 6.8 0"/></svg>"#;
const SHEET: &str = r#"
body { background: #0c0e10 !important; background-image: none !important; padding: 24px; }
.msheet { display: flex; gap: 28px; align-items: flex-start; flex-wrap: wrap; }
.mcol { display: flex; flex-direction: column; gap: 10px; width: 720px; flex: none; }
.mlab { color: #c9cfd1; font-weight: 600; font-size: 14px; }
.mframe { padding: 22px 22px 8px; border-radius: 12px;
  background: radial-gradient(900px 500px at 8% -12%, rgba(109,179,63,.10), transparent 65%), linear-gradient(180deg, #1f2428 0%, #16191c 100%); }
.new .caret { flex: none; color: var(--muted); display: inline-flex; } .new .caret svg { width: 13px; height: 13px; }
.open > .top .caret svg { transform: rotate(90deg); }
"#;

/// The page's own style: index.html's `<style>` with its slots filled as the page does, then the parts it asks for later
pub fn style(dir: &Path) -> String {
    let sheet = Sheet::new(dir);
    let index = Sheet::own(&sheet.read("index.html"));
    let from = index.find("<style>").map_or(0, |at| at + 7);
    let css = &index[from..index[from..].find("</style>").map_or(index.len(), |end| from + end)];
    let filled = sheet.style_slots().iter().fold(css.to_string(), |css, (mark, text)| css.replace(mark, &text()));
    format!("{filled}\n{}", sheet.joined(&Sheet::all_later(".css")))
}

/// An icon the page's script names (`  spinner: '<svg…>'`)
fn icon(index: &str, key: &str) -> String {
    let start = format!("  {key}: '");
    index.find(&start).map_or(String::new(), |at| {
        let rest = &index[at + start.len()..];
        rest[..rest.find('\'').unwrap_or(rest.len())].to_string()
    })
}

/// The sheet's page: `body` with its marks filled, in `css` (the page's style plus the sheet's and the mockup's own)
pub fn html(name: &str, theme: &str, css: &str, body: &str, index: &str) -> String {
    let body = [("%SPIN%", icon(index, "spinner")), ("%ROBOT%", icon(index, "robot")), ("%CHECK%", icon(index, "check")), ("%CARET%", CARET.into()), ("%POWER%", POWER.into())]
        .iter()
        .fold(body.to_string(), |text, (key, value)| text.replace(key, value));
    format!(r#"<!doctype html><html data-theme="{theme}"><head><meta charset="utf-8"><title>{name}</title><style>{css}</style></head><body>{body}</body></html>"#)
}

struct Options {
    folder: String,
    repo: String,
    theme: String,
    width: u32,
    height: u32,
    open: bool,
    plain: bool,
}

fn parse(tools: &Path, rest: &[String]) -> Result<Options, Error> {
    let usage = |why: &str| Error::Usage(format!("usage: mock <folder> [--theme T] [--width W] [--height H] [--no-open] [--plain] [--repo DIR]: {why}"));
    let mut o = Options {
        folder: String::new(),
        repo: tools.parent().unwrap_or(tools).display().to_string(),
        theme: "springnight".into(),
        width: 2280,
        height: 1100,
        open: true,
        plain: false,
    };
    let mut it = rest.iter();
    while let Some(word) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or_else(|| usage(&format!("{flag} needs a value")));
        match word.as_str() {
            "--no-open" => o.open = false,
            "--plain" => o.plain = true,
            "--repo" => o.repo = value("--repo")?,
            "--theme" => o.theme = value("--theme")?,
            "--width" => o.width = value("--width")?.parse().map_err(|_| usage("--width is a number"))?,
            "--height" => o.height = value("--height")?.parse().map_err(|_| usage("--height is a number"))?,
            flag if flag.starts_with("--") => return Err(usage(&format!("no option {flag}"))),
            _ if o.folder.is_empty() => o.folder = word.clone(),
            _ => return Err(usage("one folder")),
        }
    }
    if o.folder.is_empty() {
        return Err(usage("a folder is needed"));
    }
    Ok(o)
}

/// `mock <folder>`: the PNG's path
pub fn run(tools: &Path, rest: &[String]) -> Result<String, Error> {
    if rest.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(DESCRIPTION.to_string());
    }
    let o = parse(tools, rest)?;
    let folder = std::fs::canonicalize(&o.folder).map_err(|e| Error::Failed(format!("mock: {}: {e}", o.folder)))?;
    let name = folder.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let dir = Path::new(&o.repo).join("dashboard");
    let body = std::fs::read_to_string(folder.join("body.html")).map_err(|e| Error::Failed(format!("mock: {}/body.html: {e}", folder.display())))?;
    let extra = std::fs::read_to_string(folder.join("extra.css")).unwrap_or_default();
    let css = if o.plain { extra } else { format!("{}\n{SHEET}\n{extra}", style(&dir)) };
    let page = html(&name, &o.theme, &css, &body, &Sheet::new(&dir).read("index.html"));
    let (page_path, png) = (folder.join(format!("{name}.html")), folder.join(format!("{name}.png")));
    std::fs::write(&page_path, page).map_err(|e| Error::Failed(format!("mock: {}: {e}", page_path.display())))?;
    chrome::shoot(&page_path, &png, o.width, o.height)?;
    if o.open {
        let _ = std::process::Command::new("open").arg(&png).status();
    }
    Ok(png.display().to_string())
}
