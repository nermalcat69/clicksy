/// Quartz Event Tap listener — runs on the main thread via rdev.
///
/// Counts keystrokes, clicks, and scroll delta without recording any content.
use std::sync::Arc;
use std::sync::atomic::Ordering;

use rdev::{listen, Button, Event, EventType};
use tracing::{error, info};

use crate::state::SharedState;

/// Block until the event tap exits (error or signal).  Must be called from
/// the main thread on macOS because rdev uses the main CFRunLoop internally.
pub fn run_event_listener(state: Arc<SharedState>) {
    info!("starting event tap");

    let result = listen(move |event: Event| handle_event(&state, &event));

    match result {
        Ok(()) => {}
        Err(e) => {
            error!("event tap failed: {:?}", e);
            let bin = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "macstats".into());
            crate::accessibility::on_permission_denied(&bin);
            // Exit cleanly — launchd KeepAlive restarts us every 5 s.
            // Once Accessibility is granted the next start succeeds.
            std::process::exit(0);
        }
    }
}

fn handle_event(state: &Arc<SharedState>, event: &Event) {
    match event.event_type {
        EventType::KeyPress(_) => {
            state.keys_this_minute.fetch_add(1, Ordering::Relaxed);
            state.session_keys.fetch_add(1, Ordering::Relaxed);
            state.update_wpm();
            state.record_activity();
        }

        EventType::ButtonPress(Button::Left) => {
            state.left_clicks_this_minute.fetch_add(1, Ordering::Relaxed);
            state.session_left_clicks.fetch_add(1, Ordering::Relaxed);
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
