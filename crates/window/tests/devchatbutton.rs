use crate::common;

use common::watching::{window, Watching};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;

#[cfg(not(feature = "dev"))]
#[test]
fn the_standard_edition_has_no_dev_chat_button() {
    let (prw, _) = Watching::new();
    let harness: Harness<'static, App> = window("devchatbutton-standard.json", prw);
    assert!(harness.query_by_label("Dev chat").is_none());
}

#[cfg(feature = "dev")]
mod developer {
    use super::*;
    use crate::common::Told;
    use eframe::egui::{accesskit::Toggled, epaint::Shape};
    use egui_kittest::kittest::NodeT;
    use prw_ui::theme;
    use prw_window::chatstate::ChatUse;
    use prw_window::menuaction::MenuAction;
    use prw_window::pane::Pane;
    use serde_json::Value;
    use std::sync::{Arc, Mutex};

    use common::watching::Seen;

    fn dev_opens(seen: &Arc<Mutex<Seen>>) -> usize {
        seen.lock()
            .unwrap()
            .tool_posts
            .iter()
            .filter(|(at, body): &&(String, Value)| {
                at == "/api/chat/open" && body["args"]["name"] == "pr-watch-dev"
            })
            .count()
    }

    fn button<'a>(harness: &'a Harness<'static, App>) -> egui_kittest::Node<'a> {
        harness
            .query_all_by_label("Dev chat")
            .find(|node| node.accesskit_node().toggled().is_some())
            .expect("the side bar's Dev chat button")
    }

    fn pressed(harness: &Harness<'static, App>) -> bool {
        button(harness).accesskit_node().toggled() == Some(Toggled::True)
    }

    fn press(harness: &mut Harness<'static, App>) {
        button(harness).click();
        harness.run_steps(8);
    }

    fn dev_in_front(harness: &Harness<'static, App>) -> bool {
        harness
            .state()
            .state
            .chats
            .current()
            .and_then(|tab| tab.using.as_ref())
            .is_some_and(ChatUse::is_dev_chat)
    }

    fn tabs(harness: &Harness<'static, App>) -> usize {
        harness.state().state.chats.tabs.len()
    }

    fn behind_another(harness: &mut Harness<'static, App>) {
        harness.state_mut().open_dev_chat();
        harness.run_steps(6);
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(6);
    }

    fn violet_dots(harness: &Harness<'static, App>) -> usize {
        let violet = theme::tokens(&harness.ctx).violet;
        harness
            .output()
            .shapes
            .iter()
            .filter(
                |clipped| matches!(&clipped.shape, Shape::Circle(circle) if circle.fill == violet),
            )
            .count()
    }

    #[test]
    fn the_button_stands_below_app_tools_and_above_dev_tools_and_hides_with_dev_tools() {
        let (prw, _) = Watching::new();
        let mut harness = window("devchatbutton-place.json", prw);
        let chat = harness
            .query_all_by_label("Chat")
            .find(|node| node.accesskit_node().toggled().is_some())
            .expect("the Chat button")
            .rect();
        let dev = button(&harness).rect();
        let usage = harness
            .query_all_by_label_contains("Build usage")
            .find(|node| node.accesskit_node().toggled().is_some())
            .expect("the Build usage button")
            .rect();
        assert!(chat.bottom() <= dev.top(), "{chat:?} {dev:?}");
        assert!(dev.bottom() <= usage.top(), "{dev:?} {usage:?}");
        assert_eq!(dev.size(), usage.size());
        harness.state_mut().frame.set_dev_tools(false);
        harness.run_steps(4);
        assert!(harness.query_by_label("Dev chat").is_none());
    }

    #[test]
    fn a_press_with_no_dev_chat_starts_one_in_front_and_opens_the_shut_pane() {
        let (prw, seen) = Watching::new();
        let mut harness = window("devchatbutton-start.json", prw);
        harness.state_mut().close_pane(Pane::Chat);
        harness.run_steps(4);
        assert!(!pressed(&harness));
        press(&mut harness);
        assert!(harness.state().on_screen(Pane::Chat));
        assert_eq!(tabs(&harness), 1);
        assert!(dev_in_front(&harness));
        assert!(pressed(&harness));
        assert_eq!(dev_opens(&seen), 1);
    }

    #[test]
    fn a_press_brings_the_one_dev_chat_forward() {
        let (prw, seen) = Watching::new();
        let mut harness = window("devchatbutton-forward.json", prw);
        behind_another(&mut harness);
        assert!(!dev_in_front(&harness));
        assert!(!pressed(&harness));
        press(&mut harness);
        assert_eq!(tabs(&harness), 2);
        assert!(dev_in_front(&harness));
        assert!(pressed(&harness));
        assert_eq!(dev_opens(&seen), 1);
    }

    #[test]
    fn a_press_with_dev_chat_in_front_closes_the_pane() {
        let (prw, seen) = Watching::new();
        let mut harness = window("devchatbutton-close.json", prw);
        press(&mut harness);
        assert!(harness.state().on_screen(Pane::Chat));
        assert!(dev_in_front(&harness));
        assert!(pressed(&harness));
        press(&mut harness);
        assert!(!harness.state().on_screen(Pane::Chat));
        assert!(!pressed(&harness));
        assert_eq!(dev_opens(&seen), 1);
    }

    #[test]
    fn the_menu_bar_opens_no_second_dev_chat() {
        let (prw, seen) = Watching::new();
        let mut harness = window("devchatbutton-menubar.json", prw);
        behind_another(&mut harness);
        harness.state_mut().menu_action(MenuAction::DevChat);
        harness.run_steps(8);
        assert_eq!(tabs(&harness), 2);
        assert!(dev_in_front(&harness));
        assert_eq!(dev_opens(&seen), 1);
    }

    #[test]
    fn only_the_dev_chats_tab_has_a_violet_dot() {
        let (prw, _) = Watching::new();
        let quiet = Told {
            ok: true,
            body: serde_json::from_str(include_str!("worlds/chat-quiet.json")).unwrap(),
        };
        let prw = prw.tool_read_answers("/api/chat", vec![quiet; 40]);
        let mut harness = window("devchatbutton-dot.json", prw);
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(6);
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(6);
        assert_eq!(violet_dots(&harness), 0);
        harness.state_mut().open_dev_chat();
        harness.run_steps(8);
        assert_eq!(violet_dots(&harness), 1);
    }

    fn button_dots(harness: &Harness<'static, App>, colour: eframe::egui::Color32) -> usize {
        let rect = button(harness).rect();
        let fill = theme::tokens(&harness.ctx).mark(colour);
        harness
            .output()
            .shapes
            .iter()
            .filter(|clipped| {
                matches!(
                    &clipped.shape,
                    Shape::Circle(circle) if circle.fill == fill && rect.contains(circle.center)
                )
            })
            .count()
    }

    fn chat_body(patch: impl FnOnce(&mut Value)) -> Told {
        let mut body: Value = serde_json::from_str(include_str!("worlds/chat-quiet.json")).unwrap();
        patch(&mut body);
        Told { ok: true, body }
    }

    #[test]
    fn unread_dev_chat_behind_another_tab_shows_a_blue_dot_and_read_shows_none() {
        let (prw, _) = Watching::new();
        let unread = chat_body(|body| body["unread"] = serde_json::json!(true));
        let prw = prw.tool_read_answers("/api/chat", vec![unread; 40]);
        let mut harness = window("devchatbutton-unread.json", prw);
        behind_another(&mut harness);
        let blue = theme::tokens(&harness.ctx).blue;
        assert_eq!(button_dots(&harness, blue), 1);

        let (prw, _) = Watching::new();
        let read = chat_body(|_| {});
        let prw = prw.tool_read_answers("/api/chat", vec![read; 40]);
        let mut harness = window("devchatbutton-read.json", prw);
        behind_another(&mut harness);
        let blue = theme::tokens(&harness.ctx).blue;
        assert_eq!(button_dots(&harness, blue), 0);
    }

    #[test]
    fn waiting_dev_chat_behind_another_tab_shows_an_amber_dot() {
        let (prw, _) = Watching::new();
        let waits = chat_body(|body| body["waits"] = serde_json::json!(true));
        let prw = prw.tool_read_answers("/api/chat", vec![waits; 40]);
        let mut harness = window("devchatbutton-waits.json", prw);
        behind_another(&mut harness);
        let amber = theme::tokens(&harness.ctx).amber;
        assert_eq!(button_dots(&harness, amber), 1);
    }

    #[test]
    fn unread_dev_chat_in_front_shows_no_dot() {
        let (prw, _) = Watching::new();
        let unread = chat_body(|body| body["unread"] = serde_json::json!(true));
        let prw = prw.tool_read_answers("/api/chat", vec![unread; 40]);
        let mut harness = window("devchatbutton-front.json", prw);
        harness.state_mut().open_dev_chat();
        harness.run_steps(8);
        let blue = theme::tokens(&harness.ctx).blue;
        assert_eq!(button_dots(&harness, blue), 0);
    }
}
