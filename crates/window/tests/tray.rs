mod status_item {
    use eframe::egui::Context;
    use prw_window::appmenu::AppMenu;
    use prw_window::menuicon::{Badge, IconLook, Ink};
    use prw_window::tray::{Bar, Item, Listen, Tray, TrayShown};
    use prw_window::traymenu::Entry;
    use std::cell::RefCell;
    use std::rc::Rc;

    type Calls = Rc<RefCell<Vec<String>>>;

    struct FakeItem(Calls);

    impl Item for FakeItem {
        fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool) {
            assert_eq!(u32::try_from(rgba.len()), Ok(side * side * 4));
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
        fn set_menu(&self, entries: &[Entry]) {
            self.0.borrow_mut().push(format!("menu {}", entries.len()));
        }
        fn set_app_menu(&self, _menu: &AppMenu) {}
        fn set_highlighted(&self, highlighted: bool) {
            self.0
                .borrow_mut()
                .push(format!("highlighted {highlighted}"));
        }
    }

    struct FakeBar(Calls);

    impl Bar for FakeBar {
        fn item(&self, autosave_name: &str, _listen: Listen) -> Option<Box<dyn Item>> {
            self.0.borrow_mut().push(format!("item {autosave_name}"));
            Some(Box::new(FakeItem(Rc::clone(&self.0))))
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
        (Tray::new(Box::new(FakeBar(Rc::clone(&calls)))), calls)
    }

    #[test]
    fn the_right_click_menu_is_set_when_it_changes_and_not_again_while_it_is_the_same() {
        let (mut tray, calls) = tray();
        tray.show(&Context::default(), shown(IconLook::default(), 0, "tip"));
        let entries = vec![
            Entry::Line("Nothing waits for you".into()),
            Entry::Separator,
        ];
        tray.set_menu(entries.clone());
        tray.set_menu(entries);
        tray.set_menu(vec![Entry::Separator]);
        let menus: Vec<String> = calls
            .borrow()
            .iter()
            .filter(|call| call.starts_with("menu"))
            .cloned()
            .collect();
        assert_eq!(menus, ["menu 2", "menu 1"]);
    }

    #[test]
    fn a_removed_item_is_not_made_again_and_takes_no_menu() {
        let (mut tray, calls) = tray();
        let ctx = Context::default();
        tray.show(&ctx, shown(IconLook::default(), 0, "tip"));
        tray.remove();
        tray.show(&ctx, shown(IconLook::default(), 3, "tip"));
        tray.set_menu(vec![Entry::Separator]);
        let calls = calls.borrow();
        assert_eq!(
            calls.iter().filter(|call| call.starts_with("item")).count(),
            1
        );
        assert!(
            !calls.iter().any(|call| call.starts_with("menu")),
            "{calls:?}"
        );
    }

    fn the_status_item_is_made_with(autosave_name: &str) {
        let (mut tray, calls) = tray();
        tray.show(
            &Context::default(),
            shown(IconLook::default(), 0, "PR Watch: nothing"),
        );
        assert_eq!(calls.borrow()[0], format!("item {autosave_name}"));
        assert_eq!(Tray::AUTOSAVE_NAME, autosave_name);
    }

    #[test]
    fn the_status_item_is_made_with_the_fixed_autosave_name() {
        the_status_item_is_made_with("PRWatchStatusItem");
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
            &calls.borrow()[before..],
            ["title \" 4\""],
            "a new count sets only the title"
        );
        let after_count = calls.borrow().len();
        tray.show(&ctx, shown(IconLook::default(), 4, "new tip"));
        assert_eq!(
            &calls.borrow()[after_count..],
            ["tooltip \"new tip\""],
            "a new tip sets only the tooltip"
        );
        let after_tip = calls.borrow().len();
        tray.show(
            &ctx,
            shown(
                IconLook {
                    dot: true,
                    ..IconLook::default()
                },
                4,
                "new tip",
            ),
        );
        assert_eq!(
            &calls.borrow()[after_tip..],
            ["icon template=false"],
            "a new look sets only the icon"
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

    #[test]
    fn prepare_creates_the_status_item_before_the_first_show() {
        let (mut tray, calls) = tray();
        let ctx = Context::default();
        tray.prepare(&ctx);
        assert_eq!(
            calls
                .borrow()
                .iter()
                .filter(|call| call.starts_with("item"))
                .count(),
            1,
            "prepare creates the status item"
        );
        tray.show(&ctx, shown(IconLook::default(), 2, "tip"));
        assert_eq!(
            calls
                .borrow()
                .iter()
                .filter(|call| call.starts_with("item"))
                .count(),
            1,
            "show reuses the prepared status item"
        );
        assert!(calls.borrow().contains(&"title \" 2\"".to_string()));
    }

    #[test]
    fn highlight_forwards_dedups_and_ignores_removed_item() {
        let (mut tray, calls) = tray();
        let ctx = Context::default();
        tray.set_highlighted(true);
        assert!(calls.borrow().is_empty());

        tray.prepare(&ctx);
        tray.set_highlighted(true);
        tray.set_highlighted(true);
        tray.set_highlighted(false);
        tray.set_highlighted(false);
        tray.set_highlighted(true);
        tray.remove();
        tray.set_highlighted(false);

        let highlights: Vec<String> = calls
            .borrow()
            .iter()
            .filter(|call| call.starts_with("highlighted"))
            .cloned()
            .collect();
        assert_eq!(
            highlights,
            ["highlighted true", "highlighted false", "highlighted true"]
        );
    }
}

use crate::panelled;

mod panel {
    use super::panelled::{Asked, Panelled};
    use eframe::egui::{self, Role};
    use egui_kittest::{
        kittest::{NodeT, Queryable},
        Harness,
    };
    use prw_window::menuicon::{Badge, Ink};
    use prw_window::pane::Pane;
    use prw_window::panel::{PanelAfterHours, PanelAnswer, PanelPress, PanelRow};
    use prw_window::panelstate::{Outside, PanelAsk, PanelState};
    use prw_window::panelview::PanelView;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    const WORLD: &str = include_str!("worlds/panel.json");
    const OFF: &str = include_str!("worlds/panel-off.json");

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
        let (shared, collected) = (Rc::clone(&state), Rc::clone(&outside));
        let harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(300.0, 760.0))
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
        assert_eq!(answer.count, 6, "needs you 4 and 2 that need your call");
        assert_eq!(
            panel.state.borrow().shown(Ink::Dark).count,
            6,
            "the number after the icon"
        );
        for tile in &answer.tiles {
            let name = format!("{}, {}", tile.name, tile.count);
            panel.harness.get_by_label(&name);
        }
        panel.harness.get_by_label("2 need your call");
        assert!(
            panel
                .harness
                .query_by_label("2 need your call · 4 PRs need you")
                .is_none(),
            "the needs you tile says the rest"
        );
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
    fn a_row_shows_its_title_on_hover_only_when_cut() {
        let long = "Fix the empty cart on mobile and keep it fixed ".repeat(4);
        let long = long.trim_end().to_string();
        let title = long.clone();
        let mut panel = shown(move |answer| answer.tiles[0].rows[0].title = title);
        panel.harness.run();
        panel
            .harness
            .get_by_label(&format!("web #78 {long}, #78"))
            .hover();
        panel.harness.run_steps(8);
        panel.harness.get_by_label(&long);
        panel
            .harness
            .get_by_label("api #212 Cancel an order, #212")
            .hover();
        panel.harness.run_steps(8);
        assert_eq!(
            panel
                .harness
                .query_all_by_label_contains("Cancel an order")
                .count(),
            1,
            "the row alone: a title that fits has no tooltip"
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
                number: prw_types::PrNumber::new(99),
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
            panel.harness.query_by_label("needs you, 4").is_none(),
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
            .get_by_role_and_label(Role::Switch, "Notifications")
            .click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Switch {
                id: "notify".into(),
                on: false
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
            .find(|s| s.id == "notify")
            .unwrap()
            .on;
        assert!(!on, "the switch stands off before the next read");
    }

    #[test]
    fn working_hours_switch_toggles_working_hours_on_and_drops_settings_only_switches() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        assert!(
            panel
                .harness
                .query_by_role_and_label(Role::Switch, "Auto-rebase")
                .is_none(),
            "Auto-rebase stays in Settings"
        );
        assert!(
            panel
                .harness
                .query_by_role_and_label(Role::Switch, "Private review of my PRs")
                .is_none(),
            "Private review of my PRs stays in Settings"
        );
        panel
            .harness
            .get_by_role_and_label(Role::Switch, "Working hours")
            .click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Hours {
                from: "08:00".into(),
                to: "19:00".into(),
                on: Some(true),
            }]
        );
        let state = panel.state.borrow();
        let answer = state.answer.as_ref().unwrap();
        assert!(answer.hours.on, "working_hours.on flips at once");
        assert!(
            answer
                .switches
                .iter()
                .find(|s| s.id == "working-hours")
                .unwrap()
                .on,
            "the switch state stays in sync"
        );
    }

    #[test]
    fn a_longer_status_message_wraps_in_full_below_line_one() {
        let message = "Can't reach GitHub · VPN?";
        let mut panel = shown(|answer| {
            answer.state.at = None;
            answer.state.text = message.into();
            answer.state.tone = prw_window::panel::PanelTone::Amber;
        });
        panel.harness.run();
        panel.harness.get_by_label(message);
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
            [PanelPress::Interval {
                after: false,
                seconds: 300,
            }]
        );
    }

    #[test]
    fn the_interval_rows_are_equally_wide_and_pressed_at_their_right_end() {
        let mut panel = shown(|_| {});
        panel.harness.run();
        panel.harness.get_by_label("Check every").click();
        panel.harness.run();
        let manual = panel.harness.get_by_label("Manual").rect();
        let minutes = panel.harness.get_by_label("5 min").rect();
        assert_eq!(manual.x_range(), minutes.x_range());
        let end = egui::pos2(minutes.right() - 2.0, minutes.center().y);
        panel.harness.hover_at(end);
        panel.harness.run();
        panel.harness.drag_at(end);
        panel.harness.run();
        panel.harness.drop_at(end);
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Interval {
                after: false,
                seconds: 300,
            }]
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

    #[test]
    fn after_hours_shows_the_after_hours_interval_and_updates_it() {
        let mut panel = shown(|answer| {
            answer.after_hours = Some(prw_window::panel::PanelAfterHours {
                every: 1800,
                next: "08:00".into(),
                from: "08:00".into(),
            });
        });
        panel.harness.run();
        let node = panel.harness.get_by_label("Check every");
        assert_eq!(node.value().as_deref(), Some("until 08:00"));
        node.click();
        panel.harness.run();
        panel.harness.get_by_label("5 min").click();
        panel.harness.run();
        assert_eq!(
            panel.asked.lock().unwrap().presses,
            [PanelPress::Interval {
                after: true,
                seconds: 300,
            }]
        );
    }

    #[test]
    fn zero_tile_count_passes_contrast_in_dark_and_light() {
        let answer = PanelAnswer::default();
        let tile = prw_window::panel::PanelTile {
            id: "me".into(),
            name: "needs you".into(),
            count: 0,
            ..prw_window::panel::PanelTile::default()
        };
        for (name, palette) in [
            ("Dark", &prw_ui::themes::SPRING),
            ("Light", &prw_ui::themes::LIGHT),
        ] {
            let colour = PanelView::count_colour(&tile, &answer, palette);
            let ratio = prw_ui::theme::contrast(colour, palette.bg);
            assert!(ratio >= 4.5, "{name} zero tile contrast {ratio:.2} < 4.5");
        }
    }

    #[test]
    fn needs_you_tile_count_is_amber_and_passes_contrast_in_every_theme() {
        let answer = PanelAnswer::default();
        let tile = prw_window::panel::PanelTile {
            id: "me".into(),
            name: "needs you".into(),
            count: 4,
            ..prw_window::panel::PanelTile::default()
        };
        for scheme in prw_ui::themes::Scheme::ALL {
            let p = scheme.palette;
            let colour = PanelView::count_colour(&tile, &answer, p);
            assert_eq!(colour, p.amber, "{} needs you count", scheme.name);
            let on_bg = prw_ui::theme::contrast(colour, p.bg);
            assert!(on_bg >= 4.5, "{} amber on bg {on_bg:.2} < 4.5", scheme.name);
            let on_wash = prw_ui::theme::contrast(colour, p.blue_wash);
            assert!(
                on_wash >= 4.5,
                "{} amber on blue_wash {on_wash:.2} < 4.5",
                scheme.name
            );
        }
    }

    fn panel_rect_shapes(harness: &Harness<'static>) -> Vec<egui::epaint::RectShape> {
        fn walk(shape: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
            match shape {
                egui::Shape::Vec(items) => items.iter().for_each(|item| walk(item, out)),
                egui::Shape::Rect(rect) => out.push(rect.clone()),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &harness.output().shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    fn panel_button_fill(harness: &Harness<'static>, button: egui::Rect) -> Option<egui::Color32> {
        panel_rect_shapes(harness)
            .iter()
            .filter(|one| one.brush.is_none() && one.fill != egui::Color32::TRANSPARENT)
            .filter(|one| {
                one.rect.center().distance(button.center()) < 2.0
                    && (one.rect.size() - button.size()).length() < 6.0
            })
            .map(|one| one.fill)
            .next_back()
    }

    fn panel_button_has_frame(harness: &Harness<'static>, button: egui::Rect) -> bool {
        panel_rect_shapes(harness).iter().any(|one| {
            one.brush.is_none()
                && one.rect.center().distance(button.center()) < 2.0
                && (one.rect.size() - button.size()).length() < 6.0
                && (one.fill != egui::Color32::TRANSPARENT
                    || (one.stroke.width > 0.0 && one.stroke.color != egui::Color32::TRANSPARENT))
        })
    }

    #[test]
    fn check_now_in_panel_uses_main_button_in_every_theme() {
        for scheme in prw_ui::themes::Scheme::ALL {
            let mut panel = shown(|_| {});
            prw_ui::theme::install(&panel.harness.ctx, scheme.palette);
            panel.harness.run_steps(2);
            let t = prw_ui::theme::tokens(&panel.harness.ctx);
            let rect = panel
                .harness
                .get_by_role_and_label(Role::Button, "Check now")
                .rect();
            assert_eq!(
                panel_button_fill(&panel.harness, rect),
                Some(t.main_fill),
                "{}",
                scheme.name
            );
            assert_eq!(
                crate::common::words_ink_in(&panel.harness, "Check now", rect),
                Some(t.main_ink),
                "{}",
                scheme.name
            );
            panel
                .harness
                .get_by_role_and_label(Role::Button, "Check now")
                .hover();
            panel.harness.run_steps(2);
            assert_eq!(
                panel_button_fill(&panel.harness, rect),
                Some(t.main_hover),
                "{} hover",
                scheme.name
            );
            let (prw, _) = Panelled::new(&[WORLD]);
            let state = Rc::new(RefCell::new(PanelState::default()));
            state.borrow_mut().poll(&prw, 0.0);
            state.borrow_mut().poll(&prw, 0.0);
            let shared = Rc::clone(&state);
            let mut disabled = prw_ui::kit_harness::builder(scheme.palette, crate::common::setup)
                .with_size(egui::vec2(300.0, 760.0))
                .build_ui(move |ui| {
                    let _ = PanelView::show(ui, &shared.borrow(), true);
                });
            disabled.run_steps(2);
            let disabled_rect = disabled
                .get_by_role_and_label(Role::Button, "Check now")
                .rect();
            assert_eq!(
                panel_button_fill(&disabled, disabled_rect),
                None,
                "{} disabled",
                scheme.name
            );
            assert!(
                panel_button_has_frame(&disabled, disabled_rect),
                "{} disabled keeps hairline outline",
                scheme.name
            );
            assert_eq!(
                crate::common::words_ink_in(&disabled, "Check now", disabled_rect),
                Some(t.dim),
                "{} disabled",
                scheme.name
            );
        }
    }

    #[test]
    fn quit_pr_watch_has_a_frame_and_plain_ink_at_rest() {
        let mut panel = shown(|_| {});
        panel.harness.run_steps(2);
        let t = prw_ui::theme::tokens(&panel.harness.ctx);
        let quit = panel
            .harness
            .get_by_role_and_label(Role::Button, "Quit PR Watch");
        let rect = quit.rect();
        assert!(
            panel_button_has_frame(&panel.harness, rect),
            "Quit PR Watch must have a framed box at rest"
        );
        let ink = crate::common::words_ink_in(&panel.harness, "Quit PR Watch", rect)
            .expect("Quit PR Watch is painted");
        assert_ne!(ink, t.muted, "Quit PR Watch ink must not be muted");
        quit.click();
        panel.harness.run();
        assert_eq!(*panel.outside.borrow(), [Outside::Quit]);
    }

    #[test]
    fn at_night_the_state_never_lies_under_the_interval_pill() {
        for age in ["2 min ago", "59 min ago", "just now"] {
            let mut panel = shown(|answer| {
                answer.state.text = age.into();
                answer.after_hours = Some(PanelAfterHours {
                    every: 3600,
                    next: "20:00".into(),
                    from: "08:00".into(),
                });
            });
            panel.harness.run();
            let state = panel.harness.get_by_label(age).rect();
            let pill = panel.harness.get_by_label("Check every").rect();
            assert!(!state.intersects(pill), "{age} {state:?} under {pill:?}");
            let room = pill.left() - prw_ui::theme::ROW_GAP - state.left();
            assert_eq!(
                (state.center().y - pill.center().y).abs() < 1.0,
                state.width() <= room,
                "{age} {state:?} stands beside {pill:?} when it has the room"
            );
        }
    }

    #[test]
    fn a_wrapped_state_keeps_its_second_line_under_its_first_word() {
        let message = "Can't reach github.com, git.example.com from this Mac since 11:40";
        let mut panel = shown(|answer| {
            answer.state.at = None;
            answer.state.text = message.into();
        });
        panel.harness.run();
        let galley = panel
            .harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == message => {
                    Some(std::sync::Arc::clone(&text.galley))
                }
                _ => None,
            })
            .expect("the state is drawn as one text");
        let lefts: Vec<f32> = galley.rows.iter().map(|row| row.pos.x).collect();
        assert!(
            lefts.len() > 1 && lefts.iter().all(|left| *left == 0.0),
            "{lefts:?}"
        );
        assert_eq!(
            galley.job.sections[0].leading_space, 0.0,
            "the first line starts at the text's own left edge"
        );
    }

    #[test]
    fn standard_three_tiles_span_full_inner_width_and_empty_tiles_skip_safely() {
        let mut panel = shown(|answer| {
            answer.tiles.retain(|tile| tile.id != "mine");
        });
        panel.harness.run();
        let rects: Vec<egui::Rect> = ["needs you, 4", "reviewing, 1", "queued, 2"]
            .into_iter()
            .map(|label| panel.harness.get_by_label(label).rect())
            .collect();
        let inner = prw_ui::theme::PANEL_WIDTH - 2.0 * f32::from(prw_ui::theme::PANE_PAD);
        let expected_w = (inner - 2.0 * prw_ui::theme::SMALL_GAP) / 3.0;
        for rect in &rects {
            assert!(
                (rect.width() - expected_w).abs() < 0.5,
                "tile width {} != expected {expected_w}",
                rect.width()
            );
        }
        let span = rects[2].right() - rects[0].left();
        assert!(
            (span - inner).abs() < 1.0,
            "3-tile row span {span} != inner width {inner}"
        );

        let mut empty = shown(|answer| answer.tiles.clear());
        empty.harness.run();
        assert!(empty.harness.query_by_label("needs you, 4").is_none());
    }

    #[test]
    fn wrapped_status_on_own_line_renders_since_in_muted_ink() {
        let message = "Can't reach github.com, git.example.com from this Mac";
        let mut panel = shown(|answer| {
            answer.state.at = None;
            answer.state.text = message.into();
            answer.state.since = Some("11:40".into());
        });
        panel.harness.run();
        let t = prw_ui::theme::tokens(&panel.harness.ctx);
        let galley = panel
            .harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text().contains(message) => {
                    Some(std::sync::Arc::clone(&text.galley))
                }
                _ => None,
            })
            .expect("wrapped status is painted");
        assert!(
            galley.text().contains("since 11:40"),
            "wrapped status must include since: {:?}",
            galley.text()
        );
        let since_section = galley
            .job
            .sections
            .iter()
            .find(|section| {
                galley.text()[section.byte_range.start.0..section.byte_range.end.0]
                    .contains("since 11:40")
            })
            .expect("since has its own text section");
        assert_eq!(since_section.format.color, t.muted);
        let lefts: Vec<f32> = galley.rows.iter().map(|row| row.pos.x).collect();
        assert!(
            lefts.len() > 1 && lefts.iter().all(|left| *left == 0.0),
            "wrapped lines align under first word: {lefts:?}"
        );
        panel.harness.get_by_label_contains("since 11:40");
    }

    #[test]
    fn narrow_tile_truncates_long_label_inside_padded_bounds() {
        fn find_text(
            shapes: &[egui::epaint::ClippedShape],
            want: &str,
        ) -> Option<egui::epaint::TextShape> {
            fn walk(shape: &egui::Shape, want: &str) -> Option<egui::epaint::TextShape> {
                match shape {
                    egui::Shape::Vec(items) => items.iter().find_map(|item| walk(item, want)),
                    egui::Shape::Text(text) if text.galley.text() == want => Some(text.clone()),
                    _ => None,
                }
            }
            shapes.iter().find_map(|clipped| walk(&clipped.shape, want))
        }
        let long = "waiting on someone else";
        let mut panel = shown(|answer| {
            answer.tiles[0].name = long.into();
        });
        panel.harness.run();
        let rect = panel.harness.get_by_label(&format!("{long}, 4")).rect();
        let pad = prw_ui::theme::SMALL_GAP;
        let max_w = rect.width() - 2.0 * pad;
        let painted =
            find_text(&panel.harness.output().shapes, long).expect("tile label is painted");
        assert!(
            painted.galley.elided,
            "long tile label must elide inside {max_w:.1} px (got {:.1} px)",
            painted.galley.size().x
        );
        assert!(
            painted.galley.size().x <= max_w + 0.5,
            "tile label width {:.1} exceeds padded width {max_w:.1}",
            painted.galley.size().x
        );
        assert!(
            painted.pos.x + painted.galley.size().x <= rect.right() - pad + 0.5,
            "tile label right {:.1} crosses padded right edge {:.1}",
            painted.pos.x + painted.galley.size().x,
            rect.right() - pad
        );
    }

    #[test]
    fn more_link_shows_pointing_hand_cursor_on_hover() {
        let mut panel = shown(|answer| {
            answer.tiles[0].more = 3;
        });
        panel.harness.run();
        panel.harness.get_by_label("3 more, in the window").hover();
        panel.harness.run_steps(2);
        assert_eq!(
            panel.harness.output().platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );
    }

    #[test]
    fn a_long_repo_name_leaves_room_for_the_title_and_the_state() {
        let mut panel = shown(|answer| {
            let row = &mut answer.tiles[0].rows[0];
            row.repo = "a-very-long-repository-name-of-the-payments-team".into();
            row.right.text = "Starting in the background".into();
        });
        panel.harness.run();
        prw_ui::collision::assert_no_collisions(
            &panel.harness.ctx,
            &panel.harness.output().shapes,
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 760.0)),
        );
    }

    #[test]
    fn a_tile_with_nothing_in_it_takes_no_press() {
        let mut panel = shown(|answer| {
            answer.tiles[2].count = 0;
            answer.tiles[2].rows.clear();
        });
        panel.harness.run();
        let empty = panel.harness.get_by_label("queued, 0");
        assert!(empty.accesskit_node().is_disabled());
        empty.click();
        panel.harness.run();
        assert_eq!(panel.state.borrow().pick, "me");
    }

    #[test]
    fn the_quit_question_counts_the_reviews_that_run() {
        let words = |running: &[&str]| {
            let answer = PanelAnswer {
                running: running.iter().map(|one| (*one).to_string()).collect(),
                ..PanelAnswer::default()
            };
            [
                PanelAsk::Quit.words(&answer).1,
                PanelAsk::Shutdown.words(&answer).1,
            ]
        };
        assert_eq!(
            words(&["web #80"]),
            [
                "A review runs (web #80). Quitting stops it.",
                "web #80: a review runs. Let it finish, or stop it now."
            ]
        );
        assert_eq!(
            words(&["web #80", "api #12"]),
            [
                "2 reviews run (web #80, api #12). Quitting stops them.",
                "web #80, api #12: 2 reviews run. Let them finish, or stop them now."
            ]
        );
    }

    #[test]
    fn default_pick_selects_first_non_zero_tile() {
        let mut world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
        world["tiles"][0]["count"] = serde_json::json!(0);
        world["tiles"][0]["rows"] = serde_json::json!([]);
        world["tiles"][1]["count"] = serde_json::json!(0);
        world["tiles"][1]["rows"] = serde_json::json!([]);
        let body = world.to_string();
        let (prw, _asked) = Panelled::new(&[&body]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);
        assert_eq!(state.pick, "queued");
    }
}

mod night {
    use super::panelled::Panelled;
    use prw_window::panel::PanelAfterHours;
    use prw_window::panelstate::{PanelGo, PanelState};

    const WORLD: &str = include_str!("worlds/panel.json");

    #[test]
    fn at_night_the_daytime_pick_keeps_manual_and_the_after_hours_pick_sets_it() {
        let (prw, _) = Panelled::new(&[WORLD]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);
        let answer = state.answer.as_mut().expect("the panel read its world");
        answer.manual = false;
        answer.interval = 60;
        answer.after_hours = Some(PanelAfterHours {
            every: 3600,
            next: "2026-11-02T23:00:00Z".into(),
            from: "08:00".into(),
        });

        state.go(
            PanelGo::Every {
                after: false,
                seconds: 0,
            },
            &prw,
        );
        let answer = state.answer.as_ref().unwrap();
        assert!(!answer.manual, "the daytime pick is not tonight's rule");
        assert_eq!(answer.interval, 0);

        state.go(
            PanelGo::Every {
                after: true,
                seconds: 0,
            },
            &prw,
        );
        let answer = state.answer.as_ref().unwrap();
        assert!(answer.manual);
        let night = answer.after_hours.as_ref().unwrap();
        assert_eq!(night.every, 0);
        assert_eq!(night.next, "", "no next check in Manual");

        state.go(
            PanelGo::Every {
                after: true,
                seconds: 300,
            },
            &prw,
        );
        assert!(!state.answer.as_ref().unwrap().manual);
    }

    #[test]
    fn by_day_the_pick_sets_manual() {
        let (prw, _) = Panelled::new(&[WORLD]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);
        let answer = state.answer.as_mut().expect("the panel read its world");
        answer.after_hours = None;
        answer.manual = false;

        state.go(
            PanelGo::Every {
                after: false,
                seconds: 0,
            },
            &prw,
        );
        assert!(state.answer.as_ref().unwrap().manual);
    }
}

mod panel_place {
    use eframe::egui::{self, Pos2, RawInput, Vec2, ViewportCommand, ViewportId, ViewportInfo};
    use prw_ui::theme;
    use prw_window::panelstate::PanelState;
    use prw_window::panelwindow::PanelWindow;
    use prw_window::tray::{Click, DisplayFrame};

    fn placed_at(root_scale: f32, root_monitor: Vec2, click: Click) -> Pos2 {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let input = || {
            let mut raw = RawInput::default();
            raw.viewports.insert(
                ViewportId::ROOT,
                ViewportInfo {
                    native_pixels_per_point: Some(root_scale),
                    monitor_size: Some(root_monitor),
                    ..ViewportInfo::default()
                },
            );
            raw
        };
        let mut window = PanelWindow::default();
        let mut state = PanelState::default();
        state.open();
        ctx.run_ui(input(), |ui| window.show(ui.ctx(), &state, false))
            .textures_delta
            .clear();
        let mut out = ctx.run_ui(input(), |ui| {
            window.place(click, ui.ctx());
            window.show(ui.ctx(), &state, false);
        });
        out.textures_delta.clear();
        let panel = ViewportId::from_hash_of("prw menu-bar panel");
        let commands = &out
            .viewport_output
            .get(&panel)
            .expect("the panel's window")
            .commands;
        commands
            .iter()
            .find_map(|command| match command {
                ViewportCommand::OuterPosition(spot) => Some(*spot),
                _ => None,
            })
            .expect("the panel is placed")
    }

    #[test]
    fn a_click_on_the_icon_of_a_second_display_opens_the_panel_under_that_icon() {
        let click = Click {
            x: 3100.0,
            y: 0.0,
            width: 30.0,
            height: 24.0,
            display: Some(DisplayFrame::from_logical(1512.0, 0.0, 1920.0, 1080.0, 1.0)),
        };
        let spot = placed_at(1.0, egui::vec2(1440.0, 900.0), click);
        let icon_middle = click.x + click.width / 2.0;
        assert!(
            spot.x > icon_middle - theme::PANEL_WIDTH && spot.x < icon_middle,
            "the panel spans the icon at x {icon_middle} on the second display; it opened at {spot:?}"
        );
    }

    #[test]
    fn a_click_on_a_display_left_of_main_opens_under_the_icon() {
        let click = Click {
            x: -500.0,
            y: 0.0,
            width: 30.0,
            height: 24.0,
            display: Some(DisplayFrame::from_logical(
                -1920.0, 0.0, 1920.0, 1080.0, 1.0,
            )),
        };
        let spot = placed_at(1.0, egui::vec2(1440.0, 900.0), click);
        let icon_middle = click.x + click.width / 2.0;
        assert!(
            spot.x > icon_middle - theme::PANEL_WIDTH && spot.x < icon_middle,
            "the panel opens under the icon on the left display; it opened at {spot:?}"
        );
    }

    #[test]
    fn a_click_near_a_displays_right_edge_clamps_inside_that_display() {
        let click = Click {
            x: 3390.0,
            y: 0.0,
            width: 30.0,
            height: 24.0,
            display: Some(DisplayFrame::from_logical(1512.0, 0.0, 1920.0, 1080.0, 1.0)),
        };
        let spot = placed_at(1.0, egui::vec2(1440.0, 900.0), click);
        let expected_x = 1512.0 + 1920.0 - theme::PANEL_WIDTH - theme::PANEL_EDGE;
        assert_eq!(spot.x, expected_x);
    }

    #[test]
    fn a_click_without_a_display_frame_falls_back_to_root_monitor() {
        let click = Click {
            x: 1380.0,
            y: 0.0,
            width: 30.0,
            height: 24.0,
            display: None,
        };
        let spot = placed_at(1.0, egui::vec2(1440.0, 900.0), click);
        let expected_x = 1440.0 - theme::PANEL_WIDTH - theme::PANEL_EDGE;
        assert_eq!(spot.x, expected_x);
    }

    #[test]
    fn a_click_on_one_display_opens_at_the_same_spot_as_before() {
        let without_frame = Click {
            x: 2000.0,
            y: 0.0,
            width: 60.0,
            height: 48.0,
            display: None,
        };
        let with_frame = Click {
            display: Some(DisplayFrame::from_logical(0.0, 0.0, 1440.0, 900.0, 2.0)),
            ..without_frame
        };
        let old_spot = placed_at(2.0, egui::vec2(1440.0, 900.0), without_frame);
        let new_spot = placed_at(2.0, egui::vec2(1440.0, 900.0), with_frame);
        assert_eq!(new_spot, old_spot);
    }

    #[test]
    fn a_click_on_a_1x_display_with_a_2x_root_window_opens_under_that_icon() {
        let click = Click {
            x: 3100.0,
            y: 0.0,
            width: 30.0,
            height: 24.0,
            display: Some(DisplayFrame::from_logical(1512.0, 0.0, 1920.0, 1080.0, 1.0)),
        };
        let spot = placed_at(2.0, egui::vec2(1512.0, 982.0), click);
        let icon_middle = click.x + click.width / 2.0;
        assert!(
            spot.x > icon_middle - theme::PANEL_WIDTH && spot.x < icon_middle,
            "the panel spans the icon at x {icon_middle} on the 1x display; it opened at {spot:?}"
        );
        assert_eq!(spot.y, click.y + click.height + theme::PANEL_GAP);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn opening_the_panel_on_mac_does_not_activate_the_app_with_focus() {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let input = || {
            let mut raw = RawInput::default();
            raw.viewports.insert(
                ViewportId::ROOT,
                ViewportInfo {
                    native_pixels_per_point: Some(2.0),
                    monitor_size: Some(egui::vec2(1440.0, 900.0)),
                    ..ViewportInfo::default()
                },
            );
            raw
        };
        let mut window = PanelWindow::default();
        let mut state = PanelState::default();
        ctx.run_ui(input(), |ui| window.show(ui.ctx(), &state, false))
            .textures_delta
            .clear();
        state.open();
        let mut out = ctx.run_ui(input(), |ui| {
            window.place(
                Click {
                    x: 2000.0,
                    y: 0.0,
                    width: 60.0,
                    height: 48.0,
                    display: None,
                },
                ui.ctx(),
            );
            window.show(ui.ctx(), &state, false);
        });
        out.textures_delta.clear();
        let panel = ViewportId::from_hash_of("prw menu-bar panel");
        let commands = &out
            .viewport_output
            .get(&panel)
            .expect("the panel's window")
            .commands;
        assert!(
            commands
                .iter()
                .any(|command| matches!(command, ViewportCommand::OuterPosition(_))),
            "{commands:?}"
        );
        assert!(
            !commands.contains(&ViewportCommand::Focus),
            "macOS panel must open without activating the app: {commands:?}"
        );
    }
}

#[cfg(target_os = "macos")]
mod mac_panel {
    use super::panelled::Panelled;
    use eframe::egui::{Context, RawInput, ViewportId, ViewportInfo};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
    use objc2::{define_class, msg_send, sel, ClassType};
    use objc2_app_kit::{
        NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSPanel, NSPopUpMenuWindowLevel,
        NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::{ns_string, NSObjectNSKeyValueObservingCustomization, NSString};
    use prw_window::macpanel::{
        classify_local_mouse, panel_class, reclass_preserving_kvo, LivePanelWindow,
        LocalMouseAction, MacPanel, MacPanelConfig, MonitoredWindows, PanelHost,
    };
    use prw_window::panelstate::PanelState;
    use prw_window::panelwindow::PanelWindow;
    use prw_window::shell::ShellHost;
    use prw_window::tray::Click;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    const WORLD: &str = include_str!("worlds/panel.json");

    struct FakeHostState {
        window: Option<LivePanelWindow>,
        reclass_succeeds: bool,
        window_queries: usize,
        configured_numbers: Vec<isize>,
        ordered_front_numbers: Vec<isize>,
        installed_targets: Vec<MonitoredWindows>,
        remove_count: usize,
        dismissed: Option<Arc<AtomicBool>>,
        status_pressing: Option<Arc<AtomicBool>>,
    }

    struct FakePanelHost {
        state: Arc<Mutex<FakeHostState>>,
    }

    impl FakePanelHost {
        fn new(window: Option<LivePanelWindow>) -> (Self, Arc<Mutex<FakeHostState>>) {
            let state = Arc::new(Mutex::new(FakeHostState {
                window,
                reclass_succeeds: true,
                window_queries: 0,
                configured_numbers: Vec::new(),
                ordered_front_numbers: Vec::new(),
                installed_targets: Vec::new(),
                remove_count: 0,
                dismissed: None,
                status_pressing: None,
            }));
            (
                Self {
                    state: Arc::clone(&state),
                },
                state,
            )
        }
    }

    impl PanelHost for FakePanelHost {
        fn window(&self, _title: &str, _config: MacPanelConfig) -> Option<LivePanelWindow> {
            let mut state = self.state.lock().unwrap();
            state.window_queries += 1;
            state.window
        }

        fn configure(&mut self, _title: &str, _config: MacPanelConfig) -> bool {
            let mut state = self.state.lock().unwrap();
            let reclass_succeeds = state.reclass_succeeds;
            let Some(window) = &mut state.window else {
                return false;
            };
            let number = window.number;
            if reclass_succeeds {
                window.configured = true;
            }
            state.configured_numbers.push(number);
            reclass_succeeds
        }

        fn order_front(&mut self, _title: &str) -> bool {
            let mut state = self.state.lock().unwrap();
            let Some(window) = state.window else {
                return false;
            };
            state.ordered_front_numbers.push(window.number);
            true
        }

        fn install_monitors(
            &mut self,
            _ctx: &Context,
            targets: MonitoredWindows,
            dismissed: &Arc<AtomicBool>,
            status_pressing: &Arc<AtomicBool>,
        ) {
            let mut state = self.state.lock().unwrap();
            state.installed_targets.push(targets);
            state.dismissed = Some(Arc::clone(dismissed));
            state.status_pressing = Some(Arc::clone(status_pressing));
        }

        fn remove_monitors(&mut self) {
            let mut state = self.state.lock().unwrap();
            state.remove_count += 1;
            state.dismissed = None;
            state.status_pressing = None;
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "PrwTestKvoBase"]
        struct PrwTestKvoBase;
    );

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "PrwTestKvoTarget"]
        struct PrwTestKvoTarget;
    );

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "PrwTestKvoObserver"]
        struct PrwTestKvoObserver;
    );

    extern "C" fn remove_observer_nounwind(
        obj: &NSObject,
        observer: &NSObject,
        key_path: &NSString,
    ) {
        let () = unsafe { msg_send![obj, removeObserver: observer, forKeyPath: key_path] };
    }

    fn raw_isa(obj: &NSObject) -> &'static AnyClass {
        AsRef::<AnyObject>::as_ref(obj).class()
    }

    fn observation_info(obj: &NSObject) -> *mut c_void {
        obj.observationInfo()
    }

    #[test]
    fn mac_panel_config_uses_nonactivating_fullscreen_auxiliary_overlay() {
        let cfg = MacPanelConfig::overlay();
        assert!(cfg
            .style_mask
            .contains(NSWindowStyleMask::NonactivatingPanel));
        assert!(cfg
            .collection_behavior
            .contains(NSWindowCollectionBehavior::CanJoinAllSpaces));
        assert!(cfg
            .collection_behavior
            .contains(NSWindowCollectionBehavior::FullScreenAuxiliary));
        assert!(cfg
            .collection_behavior
            .contains(NSWindowCollectionBehavior::Stationary));
        assert!(cfg
            .collection_behavior
            .contains(NSWindowCollectionBehavior::IgnoresCycle));
        assert_eq!(cfg.level, NSPopUpMenuWindowLevel);
        assert!(cfg.level > NSFloatingWindowLevel);
        assert!(!cfg.hides_on_deactivate);
        assert!(cfg.floating_panel);
        assert!(cfg.works_when_modal);
        assert_eq!(MacPanel::new(PanelWindow::TITLE).config(), cfg);
    }

    #[test]
    fn mac_panel_class_inherits_from_nspanel_and_becomes_key_without_main() {
        let class = panel_class();
        assert_eq!(class.superclass(), Some(NSPanel::class()));
        assert!(class.responds_to(sel!(canBecomeKeyWindow)));
        assert!(class.responds_to(sel!(canBecomeMainWindow)));
        assert_eq!(class.instance_size(), NSWindow::class().instance_size());
    }

    #[test]
    fn reclass_preserving_kvo_keeps_observer_removable_across_extern_c_teardown() {
        let obj: Retained<PrwTestKvoBase> = unsafe { msg_send![PrwTestKvoBase::class(), new] };
        let observer: Retained<PrwTestKvoObserver> =
            unsafe { msg_send![PrwTestKvoObserver::class(), new] };
        let key = ns_string!("self");
        let context: *mut c_void = std::ptr::null_mut();
        unsafe {
            let () = msg_send![
                &*obj,
                addObserver: &*observer,
                forKeyPath: key,
                options: 0x03usize,
                context: context
            ];
        }

        assert!(reclass_preserving_kvo(
            &obj,
            PrwTestKvoTarget::class(),
            Some((&observer, key, 0x03)),
        ));
        assert!(reclass_preserving_kvo(
            &obj,
            PrwTestKvoTarget::class(),
            Some((&observer, key, 0x03)),
        ));
        assert!(obj.isKindOfClass(PrwTestKvoTarget::class()));
        assert_eq!(raw_isa(&obj).name(), c"NSKVONotifying_PrwTestKvoTarget");

        remove_observer_nounwind(&obj, &observer, key);

        assert_eq!(raw_isa(&obj), PrwTestKvoTarget::class());
        assert!(observation_info(&obj).is_null());
    }

    #[test]
    fn reclass_preserving_kvo_skips_swap_when_other_kvo_observer_remains() {
        let obj: Retained<PrwTestKvoBase> = unsafe { msg_send![PrwTestKvoBase::class(), new] };
        let first: Retained<PrwTestKvoObserver> =
            unsafe { msg_send![PrwTestKvoObserver::class(), new] };
        let second: Retained<PrwTestKvoObserver> =
            unsafe { msg_send![PrwTestKvoObserver::class(), new] };
        let self_key = ns_string!("self");
        let desc_key = ns_string!("description");
        let context: *mut c_void = std::ptr::null_mut();
        unsafe {
            let () = msg_send![
                &*obj,
                addObserver: &*first,
                forKeyPath: self_key,
                options: 0x03usize,
                context: context
            ];
            let () = msg_send![
                &*obj,
                addObserver: &*second,
                forKeyPath: desc_key,
                options: 0x03usize,
                context: context
            ];
        }

        assert!(!reclass_preserving_kvo(
            &obj,
            PrwTestKvoTarget::class(),
            Some((&first, self_key, 0x03)),
        ));
        assert!(!obj.isKindOfClass(PrwTestKvoTarget::class()));

        remove_observer_nounwind(&obj, &first, self_key);
        remove_observer_nounwind(&obj, &second, desc_key);

        assert_eq!(raw_isa(&obj), PrwTestKvoBase::class());
        assert!(observation_info(&obj).is_null());
    }

    #[test]
    fn status_item_press_over_300ms_closes_open_panel_without_reopening() {
        assert_eq!(
            classify_local_mouse(
                101,
                101,
                Some(77),
                NSEventType::LeftMouseDown,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::Keep,
        );
        assert_eq!(
            classify_local_mouse(
                77,
                101,
                Some(77),
                NSEventType::LeftMouseDown,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::StatusPressBegin,
        );
        assert_eq!(
            classify_local_mouse(
                77,
                101,
                Some(77),
                NSEventType::RightMouseDown,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::Dismiss,
        );
        assert_eq!(
            classify_local_mouse(
                77,
                101,
                Some(77),
                NSEventType::LeftMouseDown,
                NSEventModifierFlags::Control,
            ),
            LocalMouseAction::Dismiss,
        );
        assert_eq!(
            classify_local_mouse(
                55,
                101,
                Some(77),
                NSEventType::LeftMouseDown,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::Dismiss,
        );
        assert_eq!(
            classify_local_mouse(
                77,
                101,
                Some(77),
                NSEventType::LeftMouseUp,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::StatusPressEnd,
        );
        assert_eq!(
            classify_local_mouse(
                55,
                101,
                Some(77),
                NSEventType::LeftMouseUp,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::StatusPressEnd,
        );

        let (prw, _) = Panelled::new(&[WORLD]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);

        let bars = crate::common::bars::Bars::default();
        *bars.status_window.lock().unwrap() = Some(77);
        let mut tray = bars.tray();
        let ctx = Context::default();
        tray.prepare(&ctx);

        let (fake_host, fake_state) = FakePanelHost::new(Some(LivePanelWindow {
            number: 101,
            configured: false,
        }));
        let panel_window = PanelWindow::with_mac_panel(MacPanel::with_host(
            PanelWindow::TITLE,
            Box::new(fake_host),
        ));

        let mut host = ShellHost::default();
        host.set_tray(tray);
        host.set_panel_window(panel_window);

        let click = Click {
            x: 800.0,
            y: 0.0,
            width: 24.0,
            height: 24.0,
            display: None,
        };
        let frame_input = |time: f64, focused: Option<bool>| {
            let mut raw = RawInput {
                time: Some(time),
                ..RawInput::default()
            };
            raw.viewports.insert(
                ViewportId::ROOT,
                ViewportInfo {
                    focused,
                    ..ViewportInfo::default()
                },
            );
            raw
        };

        ctx.run_ui(frame_input(1.0, Some(false)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, None)
                .is_none());
        })
        .textures_delta
        .clear();
        assert!(!state.open);

        ctx.run_ui(frame_input(1.5, Some(true)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click))
                .is_none());
        })
        .textures_delta
        .clear();
        assert!(state.open);

        ctx.run_ui(frame_input(1.6, Some(true)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, None)
                .is_none());
        })
        .textures_delta
        .clear();
        assert!(state.open);
        assert_eq!(
            fake_state.lock().unwrap().installed_targets,
            [MonitoredWindows {
                panel: 101,
                status: Some(77),
            }],
        );

        let status_pressing = Arc::clone(
            fake_state
                .lock()
                .unwrap()
                .status_pressing
                .as_ref()
                .expect("local monitor installed"),
        );
        assert_eq!(
            classify_local_mouse(
                77,
                101,
                Some(77),
                NSEventType::LeftMouseDown,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::StatusPressBegin,
        );
        status_pressing.store(true, Ordering::Release);

        ctx.run_ui(frame_input(2.1, Some(false)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, None)
                .is_none());
        })
        .textures_delta
        .clear();
        ctx.run_ui(frame_input(2.2, Some(false)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, None)
                .is_none());
        })
        .textures_delta
        .clear();
        assert!(state.open);

        assert_eq!(
            classify_local_mouse(
                77,
                101,
                Some(77),
                NSEventType::LeftMouseUp,
                NSEventModifierFlags::empty(),
            ),
            LocalMouseAction::StatusPressEnd,
        );
        status_pressing.store(false, Ordering::Release);

        ctx.run_ui(frame_input(2.65, Some(false)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click))
                .is_none());
        })
        .textures_delta
        .clear();
        assert!(!state.open);

        ctx.run_ui(frame_input(2.70, Some(false)), |ui| {
            assert!(host
                .poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click))
                .is_none());
        })
        .textures_delta
        .clear();
        assert!(state.open);
    }

    #[test]
    fn mac_panel_reconfigures_and_rebinds_monitors_when_viewport_recreates() {
        let (fake_host, fake_state) = FakePanelHost::new(Some(LivePanelWindow {
            number: 101,
            configured: false,
        }));
        let mut window = PanelWindow::with_mac_panel(MacPanel::with_host(
            PanelWindow::TITLE,
            Box::new(fake_host),
        ));
        window.set_status_window(Some(77));

        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        let mut state = PanelState::default();

        for _ in 0..3 {
            ctx.run_ui(RawInput::default(), |ui| {
                window.show(ui.ctx(), &state, false);
            })
            .textures_delta
            .clear();
        }
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.window_queries, 0);
            assert_eq!(host.configured_numbers, [] as [isize; 0]);
            assert_eq!(host.ordered_front_numbers, [] as [isize; 0]);
            assert_eq!(host.installed_targets, [] as [MonitoredWindows; 0]);
            assert_eq!(host.remove_count, 0);
        }

        state.open();
        ctx.run_ui(RawInput::default(), |ui| {
            window.show(ui.ctx(), &state, false);
        })
        .textures_delta
        .clear();
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [101]);
            assert_eq!(host.ordered_front_numbers, [] as [isize; 0]);
            assert_eq!(
                host.installed_targets,
                [MonitoredWindows {
                    panel: 101,
                    status: Some(77),
                }],
            );
        }

        ctx.run_ui(RawInput::default(), |ui| {
            window.show(ui.ctx(), &state, false);
        })
        .textures_delta
        .clear();
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [101]);
            assert_eq!(host.ordered_front_numbers, [101]);
            assert_eq!(
                host.installed_targets,
                [MonitoredWindows {
                    panel: 101,
                    status: Some(77),
                }],
            );
        }

        for _ in 0..2 {
            ctx.run_ui(RawInput::default(), |ui| {
                window.show(ui.ctx(), &state, false);
            })
            .textures_delta
            .clear();
        }
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [101]);
            assert_eq!(host.ordered_front_numbers, [101]);
            assert_eq!(
                host.installed_targets,
                [MonitoredWindows {
                    panel: 101,
                    status: Some(77),
                }],
            );
        }

        fake_state.lock().unwrap().window = Some(LivePanelWindow {
            number: 202,
            configured: false,
        });
        for _ in 0..2 {
            ctx.run_ui(RawInput::default(), |ui| {
                window.show(ui.ctx(), &state, false);
            })
            .textures_delta
            .clear();
        }
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [101, 202]);
            assert_eq!(host.ordered_front_numbers, [101, 202]);
            assert_eq!(
                host.installed_targets,
                [
                    MonitoredWindows {
                        panel: 101,
                        status: Some(77),
                    },
                    MonitoredWindows {
                        panel: 202,
                        status: Some(77),
                    },
                ],
            );
        }

        state.close();
        window.closed();
        let queries_after_close = fake_state.lock().unwrap().window_queries;
        for _ in 0..2 {
            ctx.run_ui(RawInput::default(), |ui| {
                window.show(ui.ctx(), &state, false);
            })
            .textures_delta
            .clear();
        }
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.remove_count, 1);
            assert_eq!(host.window_queries, queries_after_close);
        }

        fake_state.lock().unwrap().window = Some(LivePanelWindow {
            number: 303,
            configured: false,
        });
        state.open();
        ctx.run_ui(RawInput::default(), |ui| {
            window.show(ui.ctx(), &state, false);
        })
        .textures_delta
        .clear();
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [101, 202, 303]);
            assert_eq!(host.ordered_front_numbers, [101, 202]);
            assert_eq!(
                host.installed_targets,
                [
                    MonitoredWindows {
                        panel: 101,
                        status: Some(77),
                    },
                    MonitoredWindows {
                        panel: 202,
                        status: Some(77),
                    },
                    MonitoredWindows {
                        panel: 303,
                        status: Some(77),
                    },
                ],
            );
        }

        ctx.run_ui(RawInput::default(), |ui| {
            window.show(ui.ctx(), &state, false);
        })
        .textures_delta
        .clear();
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [101, 202, 303]);
            assert_eq!(host.ordered_front_numbers, [101, 202, 303]);
            assert_eq!(
                host.installed_targets,
                [
                    MonitoredWindows {
                        panel: 101,
                        status: Some(77),
                    },
                    MonitoredWindows {
                        panel: 202,
                        status: Some(77),
                    },
                    MonitoredWindows {
                        panel: 303,
                        status: Some(77),
                    },
                ],
            );
        }
    }

    #[test]
    fn mac_panel_does_not_reconfigure_or_order_front_in_a_loop_when_reclass_fails() {
        let (fake_host, fake_state) = FakePanelHost::new(Some(LivePanelWindow {
            number: 404,
            configured: false,
        }));
        fake_state.lock().unwrap().reclass_succeeds = false;
        let mut window = PanelWindow::with_mac_panel(MacPanel::with_host(
            PanelWindow::TITLE,
            Box::new(fake_host),
        ));
        window.set_status_window(Some(77));

        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        let mut state = PanelState::default();

        ctx.run_ui(RawInput::default(), |ui| {
            window.show(ui.ctx(), &state, false);
        })
        .textures_delta
        .clear();

        state.open();
        ctx.run_ui(RawInput::default(), |ui| {
            window.show(ui.ctx(), &state, false);
        })
        .textures_delta
        .clear();
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [404]);
            assert_eq!(host.ordered_front_numbers, [] as [isize; 0]);
        }

        for _ in 0..4 {
            ctx.run_ui(RawInput::default(), |ui| {
                window.show(ui.ctx(), &state, false);
            })
            .textures_delta
            .clear();
        }
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [404]);
            assert_eq!(host.ordered_front_numbers, [404]);
            assert_eq!(
                host.installed_targets,
                [MonitoredWindows {
                    panel: 404,
                    status: Some(77),
                }],
            );
        }

        {
            let mut host = fake_state.lock().unwrap();
            host.reclass_succeeds = true;
            host.window = Some(LivePanelWindow {
                number: 505,
                configured: false,
            });
        }
        for _ in 0..2 {
            ctx.run_ui(RawInput::default(), |ui| {
                window.show(ui.ctx(), &state, false);
            })
            .textures_delta
            .clear();
        }
        {
            let host = fake_state.lock().unwrap();
            assert_eq!(host.configured_numbers, [404, 505]);
            assert_eq!(host.ordered_front_numbers, [404, 505]);
            assert_eq!(
                host.installed_targets,
                [
                    MonitoredWindows {
                        panel: 404,
                        status: Some(77),
                    },
                    MonitoredWindows {
                        panel: 505,
                        status: Some(77),
                    },
                ],
            );
        }
    }

    #[test]
    fn reclass_preserving_kvo_reads_raw_isa_without_unsafe_deref() {
        let source = include_str!("../src/macpanel.rs");
        assert!(
            !source.contains("(*obj_ptr).class()"),
            "macpanel.rs must read raw isa via safe AnyObject::class, not unsafe raw-pointer deref",
        );

        let obj: Retained<PrwTestKvoBase> = unsafe { msg_send![PrwTestKvoBase::class(), new] };
        let observer: Retained<PrwTestKvoObserver> =
            unsafe { msg_send![PrwTestKvoObserver::class(), new] };
        let key = ns_string!("self");
        let context: *mut c_void = std::ptr::null_mut();
        unsafe {
            let () = msg_send![
                &*obj,
                addObserver: &*observer,
                forKeyPath: key,
                options: 0x03usize,
                context: context
            ];
        }

        assert!(!reclass_preserving_kvo(
            &obj,
            PrwTestKvoTarget::class(),
            None
        ));
        assert!(!obj.isKindOfClass(PrwTestKvoTarget::class()));
        assert_eq!(raw_isa(&obj).name(), c"NSKVONotifying_PrwTestKvoBase");

        remove_observer_nounwind(&obj, &observer, key);
        assert_eq!(raw_isa(&obj), PrwTestKvoBase::class());
    }

    #[test]
    fn macpanel_reads_observation_info_without_unsafe_msg_send() {
        let source = include_str!("../src/macpanel.rs");
        assert!(
            !source.contains("msg_send![obj, observationInfo]"),
            "macpanel.rs must read observationInfo via safe NSObjectNSKeyValueObservingCustomization",
        );

        let obj: Retained<PrwTestKvoBase> = unsafe { msg_send![PrwTestKvoBase::class(), new] };
        let observer: Retained<PrwTestKvoObserver> =
            unsafe { msg_send![PrwTestKvoObserver::class(), new] };
        let key = ns_string!("self");
        assert!(obj.observationInfo().is_null());

        let context: *mut c_void = std::ptr::null_mut();
        unsafe {
            let () = msg_send![
                &*obj,
                addObserver: &*observer,
                forKeyPath: key,
                options: 0x03usize,
                context: context
            ];
        }
        assert!(!obj.observationInfo().is_null());

        remove_observer_nounwind(&obj, &observer, key);
        assert!(obj.observationInfo().is_null());
    }

    fn has_unsafe_token(line: &str) -> bool {
        let mut rest = line;
        while let Some(pos) = rest.find("unsafe") {
            let before_ok = pos == 0
                || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                    && rest.as_bytes()[pos - 1] != b'_';
            let after = &rest[pos + "unsafe".len()..];
            let after_ok = after
                .as_bytes()
                .first()
                .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
            if before_ok && after_ok {
                let trimmed_after = after.trim_start();
                if trimmed_after.starts_with('{')
                    || trimmed_after.starts_with("fn ")
                    || trimmed_after.starts_with("impl ")
                    || trimmed_after.starts_with("trait ")
                {
                    return true;
                }
            }
            rest = after;
        }
        false
    }

    #[test]
    fn is_window_configured_downcasts_panel_without_unsafe_cast() {
        let source = include_str!("../src/macpanel.rs");
        let section = source
            .split("fn is_window_configured(")
            .nth(1)
            .and_then(|rest| rest.split("\nfn ").next())
            .expect("macpanel.rs must define is_window_configured");
        let hits: Vec<(usize, &str)> = section
            .lines()
            .enumerate()
            .filter(|(_, line)| has_unsafe_token(line))
            .map(|(idx, line)| (idx + 1, line.trim()))
            .collect();
        assert!(
            hits.is_empty(),
            "is_window_configured must downcast safely without unsafe cast, found: {hits:?}",
        );

        let obj: Retained<PrwTestKvoBase> = unsafe { msg_send![PrwTestKvoBase::class(), new] };
        assert!(AsRef::<AnyObject>::as_ref(&*obj)
            .downcast_ref::<PrwTestKvoTarget>()
            .is_none());
        assert!(reclass_preserving_kvo(
            &obj,
            PrwTestKvoTarget::class(),
            None
        ));
        assert!(AsRef::<AnyObject>::as_ref(&*obj)
            .downcast_ref::<PrwTestKvoTarget>()
            .is_some());
    }

    #[test]
    fn apply_config_downcasts_panel_without_unsafe_cast() {
        let source = include_str!("../src/macpanel.rs");
        let section = source
            .split("fn apply_config(")
            .nth(1)
            .expect("macpanel.rs must define apply_config");
        let hits: Vec<(usize, &str)> = section
            .lines()
            .enumerate()
            .filter(|(_, line)| has_unsafe_token(line))
            .map(|(idx, line)| (idx + 1, line.trim()))
            .collect();
        assert!(
            hits.is_empty(),
            "apply_config must downcast safely without unsafe cast, found: {hits:?}",
        );

        let obj: Retained<PrwTestKvoBase> = unsafe { msg_send![PrwTestKvoBase::class(), new] };
        assert!(AsRef::<AnyObject>::as_ref(&*obj)
            .downcast_ref::<NSPanel>()
            .is_none());
    }
}

mod panel_handover {
    use super::panelled::Panelled;
    use eframe::egui::{self, Key};
    use egui_kittest::kittest::Queryable;
    use prw_window::panelhandover::{Handed, PanelHandover};
    use prw_window::panelstate::{PanelGo, PanelState};
    use prw_window::shell::ShellHost;
    use prw_window::tray::Click;
    use std::cell::RefCell;
    use std::rc::Rc;

    const WORLD: &str = include_str!("worlds/panel.json");

    fn loaded_open_state() -> (PanelState, Panelled) {
        let (prw, _) = Panelled::new(&[WORLD]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);
        state.open();
        (state, prw)
    }

    #[test]
    fn outside_click_closes_panel_without_prior_focus_and_keeps_in_panel_action() {
        let (mut state, _) = loaded_open_state();
        let handover = Rc::new(RefCell::new(PanelHandover::default()));
        assert_eq!(handover.borrow_mut().hand(&state, false), Handed::Opened);

        let shared = Rc::clone(&handover);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(300.0, 760.0))
                .build_ui(move |ui| {
                    shared.borrow_mut().draw(ui);
                });
        harness.run_steps(2);
        assert!(!handover.borrow_mut().take().close);

        harness.get_by_label("Check now").click();
        harness.step();
        handover.borrow_mut().dismiss_outside();

        let said = handover.borrow_mut().take();
        assert_eq!(said.go, Some(PanelGo::CheckNow));
        assert!(said.close);

        state.close();
        assert_eq!(handover.borrow_mut().hand(&state, false), Handed::Same);
        handover.borrow_mut().dismiss_outside();
        assert!(!handover.borrow_mut().take().close);
    }

    #[test]
    fn escape_and_status_item_toggle_close_panel_without_focus() {
        let (mut state, prw) = loaded_open_state();
        let handover = Rc::new(RefCell::new(PanelHandover::default()));
        assert_eq!(handover.borrow_mut().hand(&state, false), Handed::Opened);

        let shared = Rc::clone(&handover);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(300.0, 760.0))
                .build_ui(move |ui| {
                    shared.borrow_mut().draw(ui);
                });
        harness.run_steps(2);
        harness.key_press(Key::Escape);
        harness.step();
        assert!(handover.borrow_mut().take().close);

        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let mut host = ShellHost::default();
        let click = Click {
            x: 800.0,
            y: 0.0,
            width: 24.0,
            height: 24.0,
            display: None,
        };
        state.close();
        let _ = host.poll_panel_window(&ctx, &mut state, false, &prw, Some(click));
        assert!(state.open);
        let _ = host.poll_panel_window(&ctx, &mut state, false, &prw, Some(click));
        assert!(!state.open);
    }

    #[test]
    fn panel_open_and_close_paths_sync_tray_highlight() {
        use prw_window::pane::Pane;
        use prw_window::panelstate::Outside;
        use prw_window::presence::Presence;

        let (mut state, prw) = loaded_open_state();
        state.close();

        let bars = crate::common::bars::Bars::default();
        let mut tray = bars.tray();
        let ctx = egui::Context::default();
        tray.prepare(&ctx);

        let mut host = ShellHost::default();
        host.set_tray(tray);

        let click = Click {
            x: 800.0,
            y: 0.0,
            width: 24.0,
            height: 24.0,
            display: None,
        };

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, None);
        })
        .textures_delta
        .clear();
        assert_eq!(*bars.highlighted.lock().unwrap(), [false]);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click));
        })
        .textures_delta
        .clear();
        assert!(state.open);
        assert_eq!(*bars.highlighted.lock().unwrap(), [false, true]);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click));
        })
        .textures_delta
        .clear();
        assert!(!state.open);
        assert_eq!(*bars.highlighted.lock().unwrap(), [false, true, false]);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click));
        })
        .textures_delta
        .clear();
        assert!(state.open);
        assert_eq!(
            *bars.highlighted.lock().unwrap(),
            [false, true, false, true]
        );

        let mut esc = egui::RawInput::default();
        esc.events.push(egui::Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        ctx.run_ui(esc, |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, None);
        })
        .textures_delta
        .clear();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, None);
        })
        .textures_delta
        .clear();
        assert!(!state.open);
        assert_eq!(
            *bars.highlighted.lock().unwrap(),
            [false, true, false, true, false]
        );

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = host.poll_panel_window(ui.ctx(), &mut state, false, &prw, Some(click));
        })
        .textures_delta
        .clear();
        assert!(state.open);
        assert_eq!(
            *bars.highlighted.lock().unwrap(),
            [false, true, false, true, false, true]
        );

        let mut presence = Presence::default();
        let _ = host.panel_outside(
            Outside::Pane(Pane::Settings),
            &ctx,
            4.1,
            &mut state,
            &mut presence,
        );
        assert!(!state.open);
        assert_eq!(
            *bars.highlighted.lock().unwrap(),
            [false, true, false, true, false, true, false]
        );
    }
}
