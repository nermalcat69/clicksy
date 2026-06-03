use std::sync::Arc;
use std::sync::atomic::Ordering;

use rdev::{listen, Button, Event, EventType, Key};
use tracing::{error, info, warn};

use crate::state::SharedState;

pub fn run_event_listener(state: Arc<SharedState>) {
    if !crate::accessibility::request_access() {
        warn!("accessibility not granted — system dialog shown, waiting for approval");
        eprintln!(
            "\n[MacStats] Accessibility permission required.\n\
             System Settings → Privacy & Security → Accessibility\n\
             Add MacStats.app and toggle it ON.\n\
             Restarting automatically every 5 s.\n"
        );
        std::process::exit(0);
    }

    if !crate::accessibility::request_input_monitoring() {
        warn!("input monitoring not granted — system dialog shown, waiting for approval");
        eprintln!(
            "\n[MacStats] Input Monitoring permission required.\n\
             System Settings → Privacy & Security → Input Monitoring\n\
             Add MacStats.app and toggle it ON.\n\
             Restarting automatically every 5 s.\n"
        );
        std::process::exit(0);
    }

    info!("accessibility + input monitoring granted — starting event tap");

    let result = listen(move |event: Event| handle_event(&state, &event));

    match result {
        Ok(()) => {}
        Err(e) => {
            error!("event tap error: {:?}", e);
            std::process::exit(1);
        }
    }
}

/// Returns true for keys that contribute to actual typing (used for WPM).
/// Excludes modifiers, navigation, function keys, and numpad.
fn is_typing_key(key: &Key) -> bool {
    !matches!(key,
        Key::ControlLeft  | Key::ControlRight |
        Key::Alt          | Key::AltGr        |
        Key::MetaLeft     | Key::MetaRight     |
        Key::ShiftLeft    | Key::ShiftRight    |
        Key::CapsLock     | Key::Escape        |
        Key::F1  | Key::F2  | Key::F3  | Key::F4  |
        Key::F5  | Key::F6  | Key::F7  | Key::F8  |
        Key::F9  | Key::F10 | Key::F11 | Key::F12 |
        Key::UpArrow   | Key::DownArrow  |
        Key::LeftArrow | Key::RightArrow |
        Key::Home | Key::End | Key::PageUp | Key::PageDown |
        Key::Insert     | Key::PrintScreen |
        Key::ScrollLock | Key::Pause       | Key::NumLock  |
        Key::KpReturn | Key::KpMinus | Key::KpPlus |
        Key::KpMultiply | Key::KpDivide |
        Key::Kp0 | Key::Kp1 | Key::Kp2 | Key::Kp3 | Key::Kp4 |
        Key::Kp5 | Key::Kp6 | Key::Kp7 | Key::Kp8 | Key::Kp9 |
        Key::Unknown(_)
    )
}

fn handle_event(state: &Arc<SharedState>, event: &Event) {
    match &event.event_type {
        EventType::KeyPress(key) => {
            match key {
                Key::ControlLeft | Key::ControlRight => {
                    state.ctrl_held.store(true, Ordering::Relaxed);
                }
                _ => {}
            }
            state.keys_this_minute.fetch_add(1, Ordering::Relaxed);
            state.session_keys.fetch_add(1, Ordering::Relaxed);
            // Only update WPM for keys that contribute to actual typing.
            if is_typing_key(key) {
                state.record_keypress();
            }
            state.record_activity();
        }

        EventType::KeyRelease(key) => {
            match key {
                Key::ControlLeft | Key::ControlRight => {
                    state.ctrl_held.store(false, Ordering::Relaxed);
                }
                _ => {}
            }
        }

        EventType::ButtonPress(Button::Left) => {
            // On MacBooks, Ctrl+Left is a right-click (two-finger tap or Ctrl+click).
            if state.ctrl_held.load(Ordering::Relaxed) {
                state.right_clicks_this_minute.fetch_add(1, Ordering::Relaxed);
                state.session_right_clicks.fetch_add(1, Ordering::Relaxed);
            } else {
                state.left_clicks_this_minute.fetch_add(1, Ordering::Relaxed);
                state.session_left_clicks.fetch_add(1, Ordering::Relaxed);
            }
            state.record_activity();
        }

        EventType::ButtonPress(Button::Right) => {
            state.right_clicks_this_minute.fetch_add(1, Ordering::Relaxed);
            state.session_right_clicks.fetch_add(1, Ordering::Relaxed);
            state.record_activity();
        }

        EventType::MouseMove { .. } => {
            state.record_activity();
        }

        EventType::Wheel { delta_x, delta_y } => {
            let delta = (delta_x.abs() + delta_y.abs()) as f64;
            *state.scroll_this_minute.lock() += delta;
            state.record_activity();
        }

        _ => {}
    }
}
