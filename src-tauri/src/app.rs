use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use crate::engine::layout;
use crate::engine::{now_ms, Event, PersistedState, Pos, Settings, Storage, Timer};

pub struct AppInner {
    timer: Timer,
    storage: Storage,
    ticks_since_save: u32,
    /// Outer window size (physical pixels) captured when mini mode started.
    normal_outer: Option<(u32, u32)>,
}

impl AppInner {
    fn save(&self) -> Result<(), String> {
        self.storage
            .save(&self.timer.snapshot())
            .map_err(|err| err.to_string())
    }
}

type Shared = Mutex<AppInner>;

const SAVE_EVERY_TICKS: u32 = 15;

/// Moved events arrive while a programmatic move is still pairing with its
/// resize; their size can be stale, so saving then corrupts the corner.
static MOVED_SUPPRESS_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

fn suppress_moved_persist(ms: u64) {
    MOVED_SUPPRESS_UNTIL_MS.store(now_ms() as u64 + ms, Ordering::Relaxed);
}

fn moved_persist_suppressed() -> bool {
    (now_ms() as u64) < MOVED_SUPPRESS_UNTIL_MS.load(Ordering::Relaxed)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let storage = Storage::new(Storage::default_path());
            let load = storage.load();
            if let Some(issue) = &load.issue {
                eprintln!("[reminder4health] {issue}");
            }
            let timer = Timer::new(load.state, now_ms());
            let snapshot = timer.snapshot();
            if let Some(window) = app.get_webview_window("main") {
                let _ = restore_position(&window, &snapshot);
                if snapshot.runtime.mini {
                    let (width, height) = layout::mini_size(snapshot.settings.water_goal);
                    let _ = resize_anchored(app.handle(), &window, width, height);
                }
            }
            app.manage(Shared::new(AppInner {
                timer,
                storage,
                ticks_since_save: 0,
                normal_outer: None,
            }));
            // Re-save the (possibly clamped) corner so an off-screen position
            // from an older build heals on disk as well.
            if let Some(window) = app.get_webview_window("main") {
                if let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) {
                    let corner = (pos.x + size.width as i32, pos.y + size.height as i32);
                    persist_pos(app.handle(), &window, corner);
                }
            }
            if let Err(err) = apply_autostart(app.handle(), snapshot.settings.auto_start) {
                eprintln!("[reminder4health] autostart sync failed: {err}");
            }
            build_tray(app.handle())?;
            spawn_ticker(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::Moved(pos) => {
                if moved_persist_suppressed() {
                    return;
                }
                let app = window.app_handle();
                let Some(webview) = app.get_webview_window("main") else {
                    return;
                };
                if let Ok(size) = webview.outer_size() {
                    let corner = (pos.x + size.width as i32, pos.y + size.height as i32);
                    persist_pos(app, &webview, corner);
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            power,
            away,
            back,
            drink,
            drink_to,
            ack,
            snooze,
            pause_today,
            resume,
            update_settings,
            set_mini,
            resize_window
        ])
        .run(tauri::generate_context!())
        .expect("failed to run reminder4health");
}

fn apply<F>(app: &AppHandle, shared: State<'_, Shared>, mutate: F) -> Result<PersistedState, String>
where
    F: FnOnce(&mut Timer) -> Vec<Event>,
{
    let (events, snapshot) = {
        let mut guard = shared.lock().map_err(|err| err.to_string())?;
        let events = mutate(&mut guard.timer);
        let snapshot = guard.timer.snapshot();
        guard.save()?;
        (events, snapshot)
    };
    after_change(app, &events, &snapshot);
    Ok(snapshot)
}

fn after_change(app: &AppHandle, events: &[Event], snapshot: &PersistedState) {
    for event in events {
        let _ = app.emit("timer-event", event.name());
        notify(app, event);
    }
    let _ = app.emit("state-changed", snapshot);
}

fn notify(app: &AppHandle, event: &Event) {
    let (title, body) = match event {
        Event::Remind => ("该站起来活动一下了", "久坐提醒：起来走走，活动一下腰背。"),
        Event::RetryRemind => ("再次提醒：起来活动", "上一次提醒还没确认，记得站起来活动。"),
        Event::CupFull => ("该喝水啦", "已经专注一小时，去接杯水吧。"),
        Event::CupRetry => ("喝水提醒", "别忘了补充水分。"),
        Event::ReminderHide => return,
    };
    let _ = app.notification().builder().title(title).body(body).show();
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示挂件", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "toggle-pause", "暂停/恢复", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .tooltip("Reminder4Health 久坐与喝水提醒")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "toggle-pause" => toggle_pause(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn toggle_pause(app: &AppHandle) {
    let now = now_ms();
    let (events, snapshot) = {
        let shared = app.state::<Shared>();
        let Ok(mut guard) = shared.lock() else {
            return;
        };
        let paused = guard
            .timer
            .snapshot()
            .runtime
            .paused_until
            .map(|until| now < until)
            .unwrap_or(false);
        let events = if paused {
            guard.timer.resume(now)
        } else {
            guard.timer.pause_today(now)
        };
        let snapshot = guard.timer.snapshot();
        let _ = guard.save();
        (events, snapshot)
    };
    after_change(app, &events, &snapshot);
}

fn tick_once(shared: &Shared, now: i64) -> Option<(Vec<Event>, PersistedState, bool)> {
    let mut guard = shared.lock().ok()?;
    let events = guard.timer.tick(now);
    guard.ticks_since_save += 1;
    let saved = guard.ticks_since_save >= SAVE_EVERY_TICKS;
    if saved {
        guard.ticks_since_save = 0;
        let _ = guard.save();
    }
    Some((events, guard.timer.snapshot(), saved))
}

fn spawn_ticker(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let now = now_ms();
        let Some((events, snapshot, saved)) = tick_once(&app.state::<Shared>(), now) else {
            continue;
        };
        if !events.is_empty() || saved {
            after_change(&app, &events, &snapshot);
        }
    });
}

fn persist_pos(app: &AppHandle, window: &WebviewWindow, corner: (i32, i32)) {
    let corner = match work_area_for(window, corner) {
        Some(work) => layout::clamp_corner(corner, work),
        None => corner,
    };
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let Ok(mut guard) = shared.lock() else {
        return;
    };
    let pos = Pos {
        x: corner.0,
        y: corner.1,
    };
    if guard.timer.snapshot().pos == Some(pos) {
        return;
    }
    guard.timer.set_pos(pos);
    let _ = guard.save();
}

/// Work area (physical pixels) of the monitor containing `point`: prefers the
/// work-area hit, then the monitor bounds, then the window's/primary monitor.
fn work_area_for(window: &WebviewWindow, point: (i32, i32)) -> Option<(i32, i32, u32, u32)> {
    let pick = |m: &tauri::Monitor| {
        let wa = m.work_area();
        (wa.position.x, wa.position.y, wa.size.width, wa.size.height)
    };
    let within = |x: i32, y: i32, w: u32, h: u32| {
        point.0 >= x && point.0 < x + w as i32 && point.1 >= y && point.1 < y + h as i32
    };
    let monitors = window.available_monitors().ok()?;
    if let Some(m) = monitors.iter().find(|m| {
        let (x, y, w, h) = pick(m);
        within(x, y, w, h)
    }) {
        return Some(pick(m));
    }
    if let Some(m) = monitors.iter().find(|m| {
        let p = m.position();
        let s = m.size();
        within(p.x, p.y, s.width, s.height)
    }) {
        return Some(pick(m));
    }
    let fallback = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    Some(pick(&fallback))
}

fn restore_position(window: &WebviewWindow, state: &PersistedState) -> tauri::Result<()> {
    match state.pos {
        Some(pos) => {
            let size = window.outer_size()?;
            let corner = match work_area_for(window, (pos.x, pos.y)) {
                Some(work) => layout::clamp_window_corner(
                    (pos.x, pos.y),
                    (size.width, size.height),
                    work,
                ),
                None => (pos.x, pos.y),
            };
            let x = corner.0 - size.width as i32;
            let y = corner.1 - size.height as i32;
            window.set_position(PhysicalPosition::new(x, y))
        }
        None => place_default(window),
    }
}

fn place_default(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        return Ok(());
    };
    let size = window.outer_size()?;
    let scale = monitor.scale_factor();
    let wa = monitor.work_area();
    let margin_x = (28.0 * scale).round() as i32;
    let margin_y = (160.0 * scale).round() as i32;
    let x = wa.position.x + wa.size.width as i32 - size.width as i32 - margin_x;
    let y = wa.position.y + wa.size.height as i32 - size.height as i32 - margin_y;
    window.set_position(PhysicalPosition::new(x, y))
}

/// Resize keeping the bottom-right corner fixed on screen, clamped into the
/// monitor work area.
fn resize_anchored(
    app: &AppHandle,
    window: &WebviewWindow,
    width: f64,
    height: f64,
) -> tauri::Result<()> {
    let (width, height) = layout::clamp_size(width, height);
    let scale = window.scale_factor()?;
    let old_pos = window.outer_position()?;
    let old_size = window.outer_size()?;
    let new_w = (width * scale).round().max(1.0) as u32;
    let new_h = (height * scale).round().max(1.0) as u32;
    let (x, y) = layout::anchored_position(
        (old_pos.x, old_pos.y),
        (old_size.width, old_size.height),
        (new_w, new_h),
    );
    let corner = (x + new_w as i32, y + new_h as i32);
    let corner = match work_area_for(window, corner) {
        Some(work) => layout::clamp_corner(corner, work),
        None => corner,
    };
    suppress_moved_persist(500);
    window.set_position(PhysicalPosition::new(
        corner.0 - new_w as i32,
        corner.1 - new_h as i32,
    ))?;
    window.set_size(PhysicalSize::new(new_w, new_h))?;
    persist_pos(app, window, corner);
    Ok(())
}

#[tauri::command]
fn get_state(shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let guard = shared.lock().map_err(|err| err.to_string())?;
    Ok(guard.timer.snapshot())
}

#[tauri::command]
fn power(app: AppHandle, shared: State<'_, Shared>, on: bool) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.power(on, now))
}

#[tauri::command]
fn away(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.set_away(true, now))
}

#[tauri::command]
fn back(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.set_away(false, now))
}

#[tauri::command]
fn drink(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.drink(now))
}

#[tauri::command]
fn drink_to(app: AppHandle, shared: State<'_, Shared>, cup: u32) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, move |timer| timer.drink_to(cup, now))
}

#[tauri::command]
fn ack(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.ack(now))
}

#[tauri::command]
fn snooze(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.snooze(now))
}

#[tauri::command]
fn pause_today(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.pause_today(now))
}

#[tauri::command]
fn resume(app: AppHandle, shared: State<'_, Shared>) -> Result<PersistedState, String> {
    let now = now_ms();
    apply(&app, shared, |timer| timer.resume(now))
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    shared: State<'_, Shared>,
    settings: Settings,
) -> Result<PersistedState, String> {
    let now = now_ms();
    let auto_start_changed = {
        let guard = shared.lock().map_err(|err| err.to_string())?;
        guard.timer.snapshot().settings.auto_start != settings.auto_start
    };
    if auto_start_changed {
        apply_autostart(&app, settings.auto_start)?;
    }
    apply(&app, shared, move |timer| timer.update_settings(settings, now))
}

fn apply_autostart(app: &AppHandle, enable: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    let result = if enable {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|err| format!("开机自启设置失败: {err}"))
}

#[tauri::command]
fn set_mini(
    app: AppHandle,
    window: WebviewWindow,
    shared: State<'_, Shared>,
    mini: bool,
) -> Result<PersistedState, String> {
    let (snapshot, was_mini, goal, normal) = {
        let mut guard = shared.lock().map_err(|err| err.to_string())?;
        let was_mini = guard.timer.snapshot().runtime.mini;
        let normal = if mini && !was_mini {
            window.outer_size().ok().map(|size| (size.width, size.height))
        } else {
            None
        };
        guard.timer.set_mini(mini);
        let snapshot = guard.timer.snapshot();
        let goal = snapshot.settings.water_goal;
        guard.save()?;
        (snapshot, was_mini, goal, normal)
    };
    if let Some(outer) = normal {
        if let Ok(mut guard) = shared.lock() {
            guard.normal_outer = Some(outer);
        }
        let (width, height) = layout::mini_size(goal);
        let _ = resize_anchored(&app, &window, width, height);
    } else if !mini && was_mini {
        let restore = shared.lock().ok().and_then(|mut guard| guard.normal_outer.take());
        let (width, height) = match restore {
            Some((outer_w, outer_h)) => {
                let scale = window.scale_factor().unwrap_or(1.0);
                (outer_w as f64 / scale, outer_h as f64 / scale)
            }
            None => (layout::DEFAULT_WIDTH, layout::DEFAULT_HEIGHT),
        };
        let _ = resize_anchored(&app, &window, width, height);
    }
    after_change(&app, &[], &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn resize_window(
    app: AppHandle,
    window: WebviewWindow,
    width: f64,
    height: f64,
) -> Result<(), String> {
    resize_anchored(&app, &window, width, height).map_err(|err| err.to_string())
}
