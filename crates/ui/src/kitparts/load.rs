use crate::buttonpopup::ButtonPopup;
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::loadmeter::{self, Meter, MeterColours, MeterShow};
use crate::loadpanel::{LoadFor, LoadPanel};
use crate::loadreading::{Reading, Texts};
use crate::theme;
use egui::{Frame, Margin, Ui};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![Box::new(LoadMeterPart), Box::new(LoadPanelPart)]
}

pub struct LoadMeterPart;

impl Part for LoadMeterPart {
    fn id(&self) -> &'static str {
        "load-meter"
    }

    fn title(&self) -> &'static str {
        "Load meter"
    }

    fn kind(&self) -> PartKind {
        PartKind::Bar
    }

    fn note(&self) -> &'static str {
        "Top-bar Mac load average, core count, and 10-cell load meter."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::number("load", 6.0, "1-minute load average."),
            Setting::bool("cores", true, "Show the core count beside the load."),
            Setting::bool("cells", true, "Show the 10-cell load bar."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The load meter shows a tooltip on hover and has no hover fill.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks(
                "None. The load meter refreshes in the background with no busy spinner.",
            ),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let meter = Meter {
            load: if state == PartState::Error {
                28.0
            } else {
                fixture.number("load").max(0.0)
            },
            cores: 10,
            limit: 20.0,
        };
        let shown = MeterShow {
            cores: fixture.bool("cores"),
            cells: fixture.bool("cells"),
        };
        let t = theme::tokens(ui.ctx());
        let colours = MeterColours::from_palette(t);
        Frame::new()
            .fill(t.chrome)
            .inner_margin(Margin::symmetric(theme::BAR_PAD_X, theme::BAR_PAD_Y))
            .show(ui, |ui| {
                let _ = loadmeter::draw_with(ui, Some(meter), shown, colours, None);
            });
    }
}

pub struct LoadPanelPart;

impl Part for LoadPanelPart {
    fn id(&self) -> &'static str {
        "load-panel"
    }

    fn title(&self) -> &'static str {
        "Load panel"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Popup breakdown of Mac load, running processes, memory pressure, and free disk space."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["table-parts", "spinner"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::bool(
                "show_builds",
                true,
                "Include the builds disk row in the footer.",
            ),
            Setting::bool("programs_read", true, "The list of programs was read."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The load panel displays read-only metrics with no hover fill.",
            ),
            disabled: StateEntry::Lacks(
                "None. The load panel is read-only metrics and cannot be disabled.",
            ),
            busy: StateEntry::Shown,
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let about = if fixture.bool("show_builds") {
            LoadFor::Builds
        } else {
            LoadFor::Reviews
        };
        ButtonPopup::frame(ui.ctx())
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                if state == PartState::Busy {
                    LoadPanel::reading(ui);
                    return;
                }
                let df_builds = (state != PartState::Error).then(|| {
                    "Filesystem 1024-blocks Used Available Capacity iused ifree %iused Mounted on\n/dev/disk4s1 209715200 10485760 199229440 5% 100 1000 0% /Users/x/.pr-watch-dev/prw-builds\n".into()
                });
                let ps = if fixture.bool("programs_read") {
                    "\
  PID  %CPU    RSS UCOMM            ARGS
 73445 180.0 884288 rustc            /Users/x/.rustup/bin/rustc --out-dir /Users/x/Workspace/pr-watch-work.noindex/fix/target
  2043  24.0 326816 agent            /Applications/Agent.app/Contents/MacOS/agent
     1  11.8  20880 launchd          /sbin/launchd
"
                } else {
                    ""
                };
                let texts = Texts {
                    ps: ps.into(),
                    vm_stat: "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages wired down: 296144.\nPages purgeable: 7865.\nAnonymous pages: 916239.\nPages occupied by compressor: 525283.\n".into(),
                    sysctl: "hw.memsize: 34359738368\nvm.swapusage: total = 7168.00M  used = 5879.19M  free = 1288.81M  (encrypted)\nkern.memorystatus_vm_pressure_level: 2\n".into(),
                    df_main: "Filesystem 1024-blocks Used Available Capacity iused ifree %iused Mounted on\n/dev/disk3s3s1 482797652 13432920 86815616 14% 486811 868156160 0% /\n".into(),
                    df_builds,
                };
                let load = if state == PartState::Error {
                    [28.0, 22.0, 18.0]
                } else {
                    [6.0, 5.0, 4.0]
                };
                let reading = Reading::parse(load, 10, 20.0, &texts, |name| name == "agent");
                LoadPanel::draw(ui, &reading, about);
            });
    }
}
