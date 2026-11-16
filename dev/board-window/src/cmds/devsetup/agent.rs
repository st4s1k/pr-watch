// The part `agent`: the LaunchAgent that runs `prw-dev run boot` at login, the program itself with no shell above it.
use super::{home, quiet, Setup};
use crate::program::PROGRAM;
use std::fs;
use std::process::Command;

const LABEL: &str = "local.pr-watch-runner";

/// The characters a plist's text must not hold as they are
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The agent's plist, byte for byte the text python's plistlib wrote: tabs, keys sorted, a newline at the end
pub fn plist(label: &str, tools: &str, path: &str) -> String {
    let (label, tools, path) = (escaped(label), escaped(tools), escaped(path));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
\t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>{path}</string>\n\t</dict>\n\
\t<key>Label</key>\n\t<string>{label}</string>\n\
\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{tools}/{PROGRAM}</string>\n\t\t<string>run</string>\n\t\t<string>boot</string>\n\t</array>\n\
\t<key>RunAtLoad</key>\n\t<true/>\n\
\t<key>StandardErrorPath</key>\n\t<string>{tools}/state/boot.log</string>\n\
\t<key>StandardOutPath</key>\n\t<string>{tools}/state/boot.log</string>\n\
</dict>\n</plist>\n"
    )
}

pub fn agent(s: &mut Setup) {
    println!("LaunchAgent {LABEL}");
    let tools = s.t.to_string_lossy().into_owned();
    let want = plist(LABEL, &tools, &std::env::var("PATH").unwrap_or_default());
    let file = home().join(format!("Library/LaunchAgents/{LABEL}.plist"));
    let domain = format!("gui/{}", unsafe { libc::getuid() });
    let loaded = quiet(Command::new("launchctl").args(["print", &format!("{domain}/{LABEL}")]));
    let boot = format!("{tools}/{PROGRAM} run boot");
    if fs::read(&file).is_ok_and(|have| have == want.as_bytes()) && loaded {
        s.say(format!("there, runs {boot}"));
        return;
    }
    let _ = fs::create_dir_all(file.parent().unwrap_or(&file));
    let _ = fs::create_dir_all(s.t.join("state"));
    let tmp = file.with_extension("plist.tmp");
    if fs::write(&tmp, &want).and_then(|()| fs::rename(&tmp, &file)).is_err() {
        s.say(format!("not written to {}", file.display()));
        return;
    }
    if loaded {
        // only the file differs: no reload, which would run boot now, and boot starts a runner you stopped alone
        s.say(format!("written: runs {boot} at the next login"));
        return;
    }
    if quiet(Command::new("launchctl").args(["bootstrap", &domain]).arg(&file)) {
        s.say(format!("loaded: runs {boot} at login, and now"));
    } else {
        s.say(format!("written to {}, not loaded", file.display()));
        s.need(format!("launchctl bootstrap {domain} {}", file.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plist_is_plistlibs_text() {
        let want = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>/a&amp;b:/c&lt;d&gt;:/bin</string>\n\t</dict>\n\
\t<key>Label</key>\n\t<string>local.x</string>\n\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>/t/dev/board-window/target/release/prw-dev</string>\n\t\t<string>run</string>\n\t\t<string>boot</string>\n\t</array>\n\
\t<key>RunAtLoad</key>\n\t<true/>\n\t<key>StandardErrorPath</key>\n\t<string>/t/dev/state/boot.log</string>\n\t<key>StandardOutPath</key>\n\t<string>/t/dev/state/boot.log</string>\n</dict>\n</plist>\n";
        assert_eq!(plist("local.x", "/t/dev", "/a&b:/c<d>:/bin"), want);
    }
}
