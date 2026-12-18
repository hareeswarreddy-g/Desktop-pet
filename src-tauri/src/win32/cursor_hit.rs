use crate::state::RuntimeState;
use serde::Serialize;
use std::collections::HashMap;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[cfg(windows)]
use windows::Win32::Foundation::POINT;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[derive(Debug, Clone, Serialize)]
pub struct CursorProximityPayload {
    pub screen_x: i32,
    pub screen_y: i32,
    pub local_x: f64,
    pub local_y: f64,
    pub hovering_character: bool,
}

#[cfg(windows)]
pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    None
}

/// Polls global cursor coordinates via Win32 `GetCursorPos` (no key/click capture)
/// across all active companion windows (`pet-*`) so click-through windows become
/// interactive on hover and return cleanly to click-through elsewhere.
pub fn spawn_hit_test_loop(app: AppHandle) {
    thread::spawn(move || {
        let mut last_cursor_by_win: HashMap<String, (i32, i32)> = HashMap::new();

        loop {
            let (visible, click_through_locked) = {
                let state = app.state::<RuntimeState>();
                let cfg = state.app_config.lock().unwrap();
                (cfg.visible, cfg.click_through_locked)
            };

            if !visible {
                thread::sleep(Duration::from_millis(240));
                continue;
            }

            let Some((cx, cy)) = get_cursor_screen_pos() else {
                thread::sleep(Duration::from_millis(120));
                continue;
            };

            let state = app.state::<RuntimeState>();
            let mut any_near = false;

            let windows = app.webview_windows();
            for (label, window) in windows {
                if !label.starts_with("pet-") {
                    continue;
                }

                let drag_locked = state
                    .drag_locked
                    .lock()
                    .map(|set| set.contains(&label))
                    .unwrap_or(false);

                if drag_locked {
                    any_near = true;
                }

                let Ok(pos) = window.outer_position() else {
                    continue;
                };
                let Ok(size) = window.outer_size() else {
                    continue;
                };
                let scale = window.scale_factor().unwrap_or(1.0).max(1.0);

                let local_x = (cx - pos.x) as f64 / scale;
                let local_y = (cy - pos.y) as f64 / scale;
                let win_w = size.width as f64 / scale;
                let win_h = size.height as f64 / scale;

                let in_window_margin = local_x >= -140.0
                    && local_x <= win_w + 140.0
                    && local_y >= -140.0
                    && local_y <= win_h + 140.0;
                if in_window_margin {
                    any_near = true;
                }

                let hovering_hit =
                    if local_x >= 0.0 && local_x <= win_w && local_y >= 0.0 && local_y <= win_h {
                        state
                            .hit_regions
                            .lock()
                            .map(|map| {
                                map.get(&label)
                                    .map(|regions| {
                                        regions.iter().any(|r| {
                                            local_x >= r.x
                                                && local_x <= r.x + r.width
                                                && local_y >= r.y
                                                && local_y <= r.y + r.height
                                        })
                                    })
                                    .unwrap_or(false)
                            })
                            .unwrap_or(false)
                    } else {
                        false
                    };

                let should_ignore = if drag_locked {
                    false
                } else if click_through_locked {
                    true
                } else {
                    !hovering_hit
                };

                let changed = {
                    let mut guard = state.last_ignore_state.lock().unwrap();
                    if guard.get(&label).copied() != Some(should_ignore) {
                        guard.insert(label.clone(), should_ignore);
                        true
                    } else {
                        false
                    }
                };

                if changed {
                    let _ = window.set_ignore_cursor_events(should_ignore);
                }

                let moved_enough = match last_cursor_by_win.get(&label) {
                    Some(&(px, py)) => (cx - px).abs() >= 3 || (cy - py).abs() >= 3,
                    None => true,
                };

                let in_look_radius = local_x >= -360.0
                    && local_x <= win_w + 360.0
                    && local_y >= -360.0
                    && local_y <= win_h + 360.0;

                if moved_enough && in_look_radius {
                    last_cursor_by_win.insert(label.clone(), (cx, cy));
                    let _ = window.emit(
                        "pet://cursor-proximity",
                        CursorProximityPayload {
                            screen_x: cx,
                            screen_y: cy,
                            local_x,
                            local_y,
                            hovering_character: hovering_hit,
                        },
                    );
                }
            }

            if any_near {
                thread::sleep(Duration::from_millis(28));
            } else {
                thread::sleep(Duration::from_millis(95));
            }
        }
    });
}
