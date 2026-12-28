//! What is to be heard of the window (#731), without a loudspeaker: the listener looks after
//! each poll, as the window's loop has it.

mod common;

use client_core::Tool;
use common::*;
use rt3play::chrome::Control;
use rt3play::sounds::effects::{Button, Ear, Effect};

/// One that has seen the window as it is.
fn ear_of(window: &Window) -> Ear {
    let mut ear = Ear::default();
    hear(&mut ear, window);
    ear
}

fn hear(ear: &mut Ear, window: &Window) -> Vec<Effect> {
    let clock = (window.clock.paused(), window.clock.speed());
    let heard = ear.hear(&window.chrome, &window.host, clock);
    heard.into_iter().map(|one| one.effect).collect()
}

#[test]
fn buttons_buildings_and_refusals_are_heard_once() {
    let mut window = Window::opened();
    let mut ear = Ear::default();
    two_stations(&mut window);
    assert_eq!(hear(&mut ear, &window), [], "the past is not heard");
    assert_eq!(hear(&mut ear, &window), []);

    // A button goes down, and up.
    let tool = Control::Tool(Tool::Track);
    let (x, y) = window.chrome.rect_of(tool).expect("a tool").centre();
    let at = Some((x as f32, y as f32));
    window.poll(&pointer(at, true, 0.0, 1_000));
    assert_eq!(hear(&mut ear, &window), [Effect::Down(Button::Tool)]);
    window.poll(&pointer(at, true, 0.0, 1_020));
    assert_eq!(hear(&mut ear, &window), [], "it is held");
    window.poll(&pointer(at, false, 0.0, 1_040));
    assert_eq!(hear(&mut ear, &window), [Effect::Up(Button::Tool)]);

    window.click_control(Control::Route, 1_100);
    assert_eq!(hear(&mut ear, &window), [Effect::Track]);
    window.click_control(Control::Undo, 1_200);
    assert_eq!(hear(&mut ear, &window), [Effect::TakeDown]);
    window.pause_key(1_300);
    assert_eq!(hear(&mut ear, &window), [Effect::Time]);

    // A station on another one is refused.
    window.click_control(Control::Tool(Tool::Station), 1_400);
    window.click_control(Control::Focus(0), 1_500);
    hear(&mut ear, &window);
    let there = window.host.session().built_stations()[0].at;
    let there = pixel_over(&mut window, there, false);
    window.click(there, 1_600);
    assert_eq!(hear(&mut ear, &window), [Effect::Refused]);
}

#[test]
fn the_money_of_a_train_rings() {
    let mut window = Window::opened();
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    let mut ear = Ear::default();
    hear(&mut ear, &window);
    for (nth, stop) in window.host.offered_stops().into_iter().enumerate() {
        window.click_control(Control::AddStop(stop), 1_200 + 100 * nth as u64);
        assert_eq!(hear(&mut ear, &window), [Effect::Stop]);
    }
    window.click_control(Control::Dispatch, 1_500);
    hear(&mut ear, &window);
    let trains = window.host.running();
    assert_eq!(trains.len(), 1, "it is heard where it is");
    let ear = window.host.listener();
    assert!(ear.hears(trains[0].at)[0] > 0.0, "{ear:?} {trains:?}");
    let mut ear = ear_of(&window);
    // It runs until something was brought.
    for _ in 0..2_000 {
        window.host.advance(1);
        let (_, all) = window.host.session().arrivals_after(0);
        let paid = all.last().is_some_and(|one| one.dollars > 1.0);
        let rings = |one: &Effect| matches!(one, Effect::Rings(1..=10));
        let heard = hear(&mut ear, &window);
        assert_eq!(heard.iter().any(rings), paid, "{heard:?}");
        if paid {
            return;
        }
    }
    panic!("no train brought anything");
}

#[test]
fn the_buildings_of_a_game_and_its_beginning_are_heard() {
    let mut window = Window::opened();
    let story = window.host.story();
    assert_eq!((story.map.as_str(), story.fresh), ("synthetic", true));
    assert_eq!(story.ended, None);
    let before = (window.host.sites_key(), window.host.sites());
    two_stations(&mut window);
    assert!(!window.host.story().fresh, "something was done");
    let after = (window.host.sites_key(), window.host.sites());
    assert_ne!(before.0, after.0, "they are asked for again");
    assert_eq!(after.1.len(), before.1.len() + 2, "{:?}", after.1);
}
