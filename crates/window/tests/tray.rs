#![allow(clippy::disallowed_methods)]
// The menu-bar icon and its panel (part 33): the template made from the SVG against today's `app/Icon.swift` icon, the status
// item made with its fixed autosave name, and the panel's count and rows.
#[cfg(target_os = "macos")]
#[path = "common/swifticon.rs"]
mod swifticon;

#[cfg(target_os = "macos")]
mod icon {
    use super::swifticon;
    use image::RgbaImage;
    use prw_window::menuicon::{Badge, IconLook, Ink, MenuIcon};
    use std::path::PathBuf;

    fn look(name: &str) -> IconLook {
        let (badge, dot, grey) = match name {
            "plain" => (None, false, false),
            "off" => (Some(Badge::Off), false, false),
            "dot" => (None, true, false),
            "both" => (Some(Badge::Off), true, false),
            "off-grey" => (Some(Badge::Off), false, true),
            "dot-grey" => (None, true, true),
            other => panic!("no look named {other}"),
        };
        IconLook { badge, dot, grey }
    }

    /// The picture over white, the way a light menu bar shows it: a straight RGBA pixel mixed with white.
    fn over_white(image: &RgbaImage) -> Vec<u8> {
        image
            .pixels()
            .flat_map(|pixel| {
                let alpha = f32::from(pixel[3]) / 255.0;
                (0..3).map(move |c| {
                    (f32::from(pixel[c]) * alpha + 255.0 * (1.0 - alpha)).round() as u8
                })
            })
            .collect()
    }

    #[test]
    fn the_icon_made_from_the_svg_matches_the_swift_icon_within_tolerance() {
        let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("prw-menu-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).unwrap();
        let swift = swifticon::draw(&work);
        for (name, today) in &swift {
            assert_eq!(today.dimensions(), (swifticon::SIDE, swifticon::SIDE));
            let ours = MenuIcon::rgba(&look(name), Ink::Dark, swifticon::SIDE).unwrap();
            let ours = RgbaImage::from_raw(swifticon::SIDE, swifticon::SIDE, ours).unwrap();
            if let Some(dump) = std::env::var_os("PRW_DUMP") {
                let _ = today.save(std::path::Path::new(&dump).join(format!("{name}-swift.png")));
                let _ = ours.save(std::path::Path::new(&dump).join(format!("{name}-ours.png")));
            }
            let (a, b) = (over_white(today), over_white(&ours));
            let total: u64 = a
                .iter()
                .zip(&b)
                .map(|(x, y)| u64::from(x.abs_diff(*y)))
                .sum();
            let mean = total as f64 / a.len() as f64;
            let outliers = a
                .chunks(3)
                .zip(b.chunks(3))
                .filter(|(x, y)| x.iter().zip(*y).any(|(p, q)| p.abs_diff(*q) > 96))
                .count();
            let share = outliers as f64 / f64::from(swifticon::SIDE * swifticon::SIDE);
            assert!(
                mean < 2.0,
                "{name}: the SVG icon drifted from app/Icon.swift, mean channel difference {mean:.3} (limit 2.0)"
            );
            assert!(
                share < 0.015,
                "{name}: the SVG icon differs from app/Icon.swift on {:.2} % of its pixels (limit 1.5 %)",
                share * 100.0
            );
        }
        let _ = std::fs::remove_dir_all(&work);
    }
}

mod status_item {
    use eframe::egui::Context;
    use prw_window::menuicon::{Badge, IconLook, Ink};
    use prw_window::tray::{Bar, Click, Item, Tray, TrayShown};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::Sender;

    /// What a fake menu bar was asked, in order.
    type Calls = Rc<RefCell<Vec<String>>>;

    struct FakeItem(Calls);

    impl Item for FakeItem {
        fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool) {
            assert_eq!(rgba.len() as u32, side * side * 4);
            self.0
                .borrow_mut()
                .push(format!("icon template={template}"));
        }
        fn set_title(&self, title: &str) {
            self.0.borrow_mut().push(format!("title {title:?}"));
        }
        fn set_tooltip(&self, tip: &str) {
            self.0.borrow_mut().push(format!("tooltip {tip:?}"));
        }
    }

    struct FakeBar(Calls);

    impl Bar for FakeBar {
        fn item(
            &self,
            autosave_name: &str,
            _clicks: Sender<Click>,
            _wake: Context,
        ) -> Option<Box<dyn Item>> {
            self.0.borrow_mut().push(format!("item {autosave_name}"));
            Some(Box::new(FakeItem(self.0.clone())))
        }
    }

    fn shown(look: IconLook, count: usize, tip: &str) -> TrayShown {
        TrayShown {
            look,
            ink: Ink::Dark,
            count,
            tip: tip.into(),
        }
    }

    fn tray() -> (Tray, Calls) {
        let calls = Calls::default();
        (Tray::new(Box::new(FakeBar(calls.clone()))), calls)
    }

    #[test]
    fn the_status_item_is_made_with_the_fixed_autosave_name() {
        let (mut tray, calls) = tray();
        tray.show(
            &Context::default(),
            shown(IconLook::default(), 0, "PR Watch: nothing"),
        );
        assert_eq!(calls.borrow()[0], "item PRWatchStatusItem");
        assert_eq!(Tray::AUTOSAVE_NAME, "PRWatchStatusItem");
    }

    #[test]
    fn the_item_shows_the_look_the_count_and_the_tip() {
        let (mut tray, calls) = tray();
        let off = IconLook {
            badge: Some(Badge::Off),
            dot: false,
            grey: true,
        };
        tray.show(&Context::default(), shown(off, 3, "PR Watch: shut down"));
        let calls = calls.borrow();
        assert!(
            calls.contains(&"icon template=false".to_string()),
            "a badge keeps its colours: {calls:?}"
        );
        assert!(
            calls.contains(&"title \" 3\"".to_string()),
            "the count, after the icon: {calls:?}"
        );
        assert!(
            calls.contains(&"tooltip \"PR Watch: shut down\"".to_string()),
            "{calls:?}"
        );
    }

    #[test]
    fn a_plain_icon_is_a_template_and_no_count_has_no_title() {
        let (mut tray, calls) = tray();
        tray.show(&Context::default(), shown(IconLook::default(), 0, "tip"));
        let calls = calls.borrow();
        assert!(
            calls.contains(&"icon template=true".to_string()),
            "{calls:?}"
        );
        assert!(calls.contains(&"title \"\"".to_string()), "{calls:?}");
    }

    #[test]
    fn nothing_is_set_again_while_what_it_shows_is_the_same() {
        let (mut tray, calls) = tray();
        let ctx = Context::default();
        tray.show(&ctx, shown(IconLook::default(), 2, "tip"));
        let before = calls.borrow().len();
        tray.show(&ctx, shown(IconLook::default(), 2, "tip"));
        assert_eq!(calls.borrow().len(), before, "the same look sets nothing");
        tray.show(&ctx, shown(IconLook::default(), 4, "tip"));
        assert_eq!(
            calls.borrow().len(),
            before + 3,
            "a new count sets the icon, the title and the tip again"
        );
        assert_eq!(
            calls
                .borrow()
                .iter()
                .filter(|call| call.starts_with("item"))
                .count(),
            1,
            "the item is made once"
        );
    }
}

#[path = "common/panelled.rs"]
mod panelled;

mod panel {
    use super::panelled::{Asked, Panelled};
    use eframe::egui::{self, Role};
    use egui_kittest::{kittest::Queryable, Harness};
    use prw_window::menuicon::{Badge, Ink};
    use prw_window::pane::Pane;
    use prw_window::panel::{PanelAnswer, PanelPress, PanelRow};
    use prw_window::panelstate::{Outside, PanelState};
    use prw_window::panelview::PanelView;
    use prw_window::window::Window;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    const WORLD: &str = include_str!("worlds/panel.json");
    const OFF: &str = include_str!("worlds/panel-off.json");

    /// A panel that has read `world`, the `prw` that answered it and the panel's window over them.
    struct Shown {
        state: Rc<RefCell<PanelState>>,
        outside: Rc<RefCell<Vec<Outside>>>,
        asked: Arc<Mutex<Asked>>,
        harness: Harness<'static>,
    }

    fn shown(change: impl FnOnce(&mut PanelAnswer)) -> Shown {
        let (prw, asked) = Panelled::new(&[WORLD]);
        draw(prw, asked, change)
    }

    fn draw(
        prw: Panelled,
        asked: Arc<Mutex<Asked>>,
        change: impl FnOnce(&mut PanelAnswer),
    ) -> Shown {
        let state = Rc::new(RefCell::new(PanelState::default()));
        state.borrow_mut().poll(&prw, 0.0);
        state.borrow_mut().poll(&prw, 0.0);
        change(
            state
                .borrow_mut()
                .answer
                .as_mut()
                .expect("the panel read its world"),
        );
        let outside = Rc::new(RefCell::new(Vec::new()));
        let (shared, collected) = (state.clone(), outside.clone());
        let harness = Harness::builder()
            .with_size(egui::vec2(300.0, 760.0))
            .with_context_setup(Window::setup)
            .build_ui(move |ui| {
                let go = PanelView::show(ui, &shared.borrow(), false);
                if let Some(go) = go {
                    if let Some(out) = shared.borrow_mut().go(go, &prw) {
                        collected.borrow_mut().push(out);
                    }
                }
            });
        Shown {
            state,
            outside,
            asked,
            harness,
        }
    }

    /// A button by its name: the first on the panel, or the last, which is the one a question draws under the first line.
    fn button<'h>(
        harness: &'h Harness<'static>,
        name: &'h str,
        last: bool,
    ) -> egui_kittest::Node<'h> {
        let mut all = harness.get_all_by_role_and_label(Role::Button, name);
        let found = if last { all.next_back() } else { all.next() };
        found.unwrap_or_else(|| panic!("no button named {name}"))
    }

    #[test]
    fn the_panel_draws_the_count_the_cards_state_gives() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        let answer = panel.state.borrow().answer.clone().unwrap();
        assert_eq!(answer.count, 5, "your turn 3 and 2 that need your call");
        assert_eq!(
            panel.state.borrow().shown(Ink::Dark).count,
            5,
            "the number after the icon"
        );
        for tile in &answer.tiles {
            let name = format!("{}, {}", tile.name, tile.count);
            panel.harness.get_by_label(&name);
        }
        panel
            .harness
            .get_by_label("2 need your call · 3 PRs: your turn");
        panel.harness.get_by_label("2 min ago");
    }

    #[test]
    fn a_row_opens_the_pr_on_github() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel
            .harness
            .get_by_label("web #78 Fix the empty cart on mobile, #78")
            .click();
        panel.harness.run();
        assert_eq!(
            *panel.outside.borrow(),
            [Outside::Url("https://github.com/acme/web/pull/78".into())]
        );
    }

    #[test]
    fn a_tile_picks_its_list() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        assert!(panel
            .harness
            .query_by_label("orders #305 Drop the old export, waits")
            .is_none());
        panel.harness.get_by_label("queued, 2").click();
        panel.harness.run();
        assert_eq!(panel.state.borrow().pick, "queued");
        panel
            .harness
            .get_by_label("orders #305 Drop the old export, waits");
        assert!(panel
            .harness
            .query_by_label("web #78 Fix the empty cart on mobile, #78")
            .is_none());
    }

    #[test]
    fn a_list_stops_at_its_rows_and_counts_the_rest() {
        let mut panel = shown(|answer| {
            let tile = &mut answer.tiles[0];
            tile.more = 3;
            tile.rows.push(PanelRow {
                number: 99,
                ..PanelRow::default()
            });
        });
        panel.harness.run();
        panel.harness.get_by_label("3 more, in the window").click();
        panel.harness.run();
        assert_eq!(*panel.outside.borrow(), [Outside::Pane(Pane::Reviews)]);
    }

    #[test]
    fn shut_down_asks_first_and_cancel_sends_nothing() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        button(&panel.harness, "Shut down", false).click();
        panel.harness.run();
        panel.harness.get_by_label("Shut down PR Watch?");
        assert!(
            panel.asked.lock().unwrap().presses.is_empty(),
            "nothing is sent before the yes"
        );
        panel.harness.get_by_label("Cancel").click();
        panel.harness.run();
        assert!(
            panel.asked.lock().unwrap().presses.is_empty(),
            "Cancel sends nothing"
        );
        assert!(panel
            .harness
            .query_by_label("Shut down PR Watch?")
            .is_none());

        button(&panel.harness, "Shut down", false).click();
        panel.harness.run();
        button(&panel.harness, "Shut down", true).click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Shutdown { review: None }]
        );
    }

    #[test]
    fn shut_down_with_a_review_running_offers_finish_or_stop() {
        let mut panel = shown(|answer| answer.running = vec!["api #7".into()]);
        panel.harness.run();
        button(&panel.harness, "Shut down", false).click();
        panel.harness.run();
        panel.harness.get_by_label("Shut down and stop it").click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Shutdown {
                review: Some("stop".into())
            }]
        );
    }

    #[test]
    fn a_shut_down_panel_offers_power_on_and_nothing_else_to_press() {
        let (prw, asked) = Panelled::new(&[OFF]);
        let mut panel = draw(prw, asked, |_| {});
        panel.harness.run();
        assert_eq!(
            panel.state.borrow().shown(Ink::Dark).look.badge,
            Some(Badge::Off)
        );
        panel.harness.get_by_label("Shut down");
        panel.harness.get_by_label_contains("since ");
        assert!(
            panel.harness.query_by_label("Check now").is_none(),
            "no check while it is off"
        );
        assert!(
            panel.harness.query_by_label("your turn, 4").is_none(),
            "no tiles while it is off"
        );
        panel.harness.get_by_label("Power on").click();
        panel.harness.run();
        assert_eq!(panel.asked.lock().unwrap().presses, [PanelPress::PowerOn]);
    }

    #[test]
    fn a_switch_moves_at_once_and_is_pressed() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel
            .harness
            .get_by_role_and_label(Role::CheckBox, "Auto-rebase")
            .click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Switch {
                id: "auto-rebase".into(),
                on: true
            }]
        );
        let on = panel
            .state
            .borrow()
            .answer
            .as_ref()
            .unwrap()
            .switches
            .iter()
            .find(|s| s.id == "auto-rebase")
            .unwrap()
            .on;
        assert!(on, "the switch stands on before the next read");
    }

    #[test]
    fn a_choice_of_the_interval_is_pressed() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel.harness.get_by_label("Check every").click();
        panel.harness.run();
        panel.harness.get_by_label("5 min").click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Interval { seconds: 300 }]
        );
    }

    #[test]
    fn a_new_release_opens_the_update_dialog_of_the_window() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel.harness.get_by_label("Update").click();
        panel.harness.run();
        assert_eq!(*panel.outside.borrow(), [Outside::Update]);
    }

    #[test]
    fn check_now_is_the_windows() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel.harness.get_by_label("Check now").click();
        panel.harness.run();
        assert_eq!(*panel.outside.borrow(), [Outside::CheckNow]);
    }

    #[test]
    fn quit_asks_first_only_while_a_review_runs() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel.harness.get_by_label("Quit PR Watch").click();
        panel.harness.run();
        assert_eq!(*panel.outside.borrow(), [Outside::Quit]);

        let mut running = shown(|answer| answer.running = vec!["api #7".into()]);
        running.harness.run();
        running.harness.get_by_label("Quit PR Watch").click();
        running.harness.run();
        assert!(
            running.outside.borrow().is_empty(),
            "the question stands first"
        );
        running.harness.get_by_label("Quit PR Watch?");
        running.harness.get_by_label("Cancel").click();
        running.harness.run();
        assert!(running.outside.borrow().is_empty(), "Cancel quits nothing");
        running.harness.get_by_label("Quit PR Watch").click();
        running.harness.run();
        running.harness.get_by_label("Quit").click();
        running.harness.run();
        assert_eq!(*running.outside.borrow(), [Outside::Quit]);
    }

    #[test]
    fn each_menu_row_opens_its_pane_in_the_window() {
        for (row, pane) in [
            ("Open PR Watch", Pane::List),
            ("Logs", Pane::Logs),
            ("Errors, 2 open", Pane::Errors),
            ("Sessions", Pane::Sessions),
            ("Settings…", Pane::Settings),
        ] {
            let mut panel = shown(|_| {});
            panel.harness.run();
            panel.harness.get_by_label(row).click();
            panel.harness.run();
            assert_eq!(*panel.outside.borrow(), [Outside::Pane(pane)], "{row}");
        }
    }

    #[test]
    fn the_panel_reads_at_once_when_it_opens_and_not_every_frame() {
        let (prw, asked) = Panelled::new(&[WORLD]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 1.0);
        assert_eq!(
            asked.lock().unwrap().panel_reads,
            1,
            "one read in a few seconds while it is shut"
        );
        state.poll(&prw, 1.0);
        state.poll(&prw, 12.0);
        assert_eq!(
            asked.lock().unwrap().panel_reads,
            2,
            "every ten seconds while it is shut"
        );
        state.open();
        state.poll(&prw, 12.1);
        state.poll(&prw, 12.1);
        assert_eq!(asked.lock().unwrap().panel_reads, 3, "at once as it opens");
        state.poll(&prw, 13.0);
        state.poll(&prw, 15.0);
        assert_eq!(
            asked.lock().unwrap().panel_reads,
            4,
            "every two seconds while it is open"
        );
    }
}
