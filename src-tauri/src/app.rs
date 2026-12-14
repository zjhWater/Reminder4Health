use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow,
    WindowEvent,
};
use tauri_plugin_notification::{Action, ActionType, NotificationExt};

use crate::engine::layout;
use crate::engine::history;
use crate::engine::timer::tick_with_desktop;
use crate::engine::{
    now_ms, CloseAction, DesktopEvent, Event, HistoryReport, InputActivity, PersistedState, Pos,
    Settings, Storage, Timer,
};
use crate::windows_input::InputMonitor;
use crate::windows_shell::{fullscreen_active, Balloon};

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
/// 拖动结束后的角吸附检测：最后一次移动时间 + 是否有待检查的移动。
static LAST_MOVE_MS: AtomicU64 = AtomicU64::new(0);
static SNAP_PENDING: AtomicBool = AtomicBool::new(false);
const SNAP_SETTLE_MS: u64 = 150;
const SNAP_THRESHOLD_LOGICAL: f64 = 48.0;

fn suppress_moved_persist(ms: u64) {
    MOVED_SUPPRESS_UNTIL_MS.store(now_ms() as u64 + ms, Ordering::Relaxed);
    SNAP_PENDING.store(false, Ordering::Release);
}

fn moved_persist_suppressed() -> bool {
    (now_ms() as u64) < MOVED_SUPPRESS_UNTIL_MS.load(Ordering::Relaxed)
}

fn note_window_moved() {
    LAST_MOVE_MS.store(now_ms() as u64, Ordering::Relaxed);
    SNAP_PENDING.store(true, Ordering::Release);
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .on_page_load(|window, payload| {
            // 配置窗口在 setup 状态注册前可能已开始加载；页面加载完成后再初始化。
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
                && window.app_handle().try_state::<Shared>().is_some()
            {
                let _ = window.eval("window.dispatchEvent(new Event('app-page-loaded'))");
            }
        })
        .setup(|app| {
            // 隔离存档：仅当显式设置环境变量时启用，便于 UI/勿扰冒烟测试，
            // 不污染真实 %APPDATA%\Reminder4Health\state.json。默认行为不变。
            let storage = match std::env::var_os("REMINDER4HEALTH_STATE") {
                Some(dir) => Storage::new(std::path::PathBuf::from(dir).join("state.json")),
                None => Storage::new(Storage::default_path()),
            };

            let load = storage.load();
            if let Some(issue) = &load.issue {
                eprintln!("[reminder4health] {issue}");
            }
            let timer = Timer::new(load.state, now_ms());
            let snapshot = timer.snapshot();
            if let Some(window) = app.get_webview_window("main") {
                let _ = restore_position(&window, &snapshot);
                if snapshot.runtime.mini {
                    let (width, height) = layout::mini_size(
                        snapshot.settings.water_goal,
                        snapshot.settings.scale,
                    );
                    let _ = resize_anchored(app.handle(), &window, width, height);
                }
            }
            app.manage(Shared::new(AppInner {
                timer,
                storage,
                ticks_since_save: 0,
                normal_outer: None,
            }));
            // 状态就绪后再通知预创建页面；即使错过加载事件也能安全重读。
            for label in ["main", "settings", "summary"] {
                if let Some(window) = app.get_webview_window(label) {
                    let _ = window.eval("window.dispatchEvent(new Event('app-page-loaded'))");
                }
            }
            // Re-save the (possibly clamped) corner so an off-screen position
            // from an older build heals on disk as well.
            if let Some(window) = app.get_webview_window("main") {
                if let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) {
                    let corner = (pos.x + size.width as i32, pos.y + size.height as i32);
                    persist_pos(app.handle(), &window, corner);
                }
            }
            // 隔离测试实例不读写日常自启注册表。
            if std::env::var_os("REMINDER4HEALTH_STATE").is_none() {
                if let Err(err) = apply_autostart(app.handle(), snapshot.settings.auto_start) {
                    eprintln!("[reminder4health] autostart sync failed: {err}");
                }
            }
            build_tray(app.handle())?;
            configure_notifications(app.handle());
            crate::outside_click::init(app.handle());
            spawn_ticker(app.handle().clone());
            spawn_snap_watcher(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            match event {
                // 配置窗口常驻：所有窗口关闭都转为隐藏，避免销毁后无法重新打开。
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                WindowEvent::Moved(pos) => {
                    if window.label() != "main" {
                        return;
                    }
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
                    note_window_moved();
                }
                _ => {}
            }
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
            close_from_button,
            resize_window,
            history_report,
            open_settings,
            close_settings,
            hide_toast,
            open_from_toast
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

#[derive(Clone, serde::Serialize)]
struct ToastPayload<'a> {
    title: &'a str,
    body: &'a str,
}

fn notify(app: &AppHandle, event: &Event) {
    let (title, body, cup) = match event {
        Event::Remind => ("该站起来活动一下了", "久坐提醒：起来走走，活动一下腰背。", false),
        Event::RetryRemind => ("再次提醒：起来活动", "上一次提醒还没确认，记得站起来活动。", false),
        Event::CupFull | Event::CupRetry => ("该喝水啦", "已经专注一小时，去接杯水吧。", true),
        Event::ReminderHide => {
            hide_toast_window(app);
            return;
        }
    };
    // Windows 通知可能被系统全局关闭，此时 toast 和托盘气泡都不会出现。
    // 控件隐藏时用独立文字提示窗提醒，不展开挂件。
    let main_hidden = app
        .get_webview_window("main")
        .and_then(|window| window.is_visible().ok())
        .is_some_and(|visible| !visible);
    if main_hidden {
        show_toast(app, title, body);
        return;
    }
    let mut notification = app.notification().builder().title(title).body(body);
    if cup {
        notification = notification.action_type_id("drink");
    }
    let _ = notification.show();
}

fn show_toast(app: &AppHandle, title: &str, body: &str) {
    let Some(window) = app.get_webview_window("toast") else {
        return;
    };
    let _ = app.emit_to("toast", "toast-show", ToastPayload { title, body });
    position_toast(&window);
    let _ = window.show();
}

fn hide_toast_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("toast") {
        let _ = window.hide();
    }
}

/// 贴在主屏右下角任务栏上方，和 Windows 通知的位置一致。
fn position_toast(window: &WebviewWindow) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return;
    };
    let Ok(size) = window.outer_size() else {
        return;
    };
    let area = monitor.work_area();
    let margin = (12.0 * monitor.scale_factor()).round() as i32;
    let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
    let y = area.position.y + area.size.height as i32 - size.height as i32 - margin;
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

fn configure_notifications(app: &AppHandle) {
    // 插件 2.8.1 在 Windows toast 显示期间支持按钮回调；通知中心旧通知不保证回调。
    let action = Action::builder("drink", "已喝一杯 / I drank a cup").build();
    if let Err(err) = app
        .notification()
        .register_action_types(vec![ActionType::builder("drink").actions(vec![action]).build()])
    {
        eprintln!("[reminder4health] notification action registration failed: {err}");
        return;
    }
    let action_app = app.clone();
    let _ = app.notification().on_action(move |action| {
        if action.action_id() != "drink" {
            return;
        }
        let app = action_app.clone();
        let now = now_ms();
        if let Ok(snapshot) = (|| -> Result<PersistedState, String> {
            let shared = app.state::<Shared>();
            let mut guard = shared.lock().map_err(|err| err.to_string())?;
            guard.timer.drink(now);
            let snapshot = guard.timer.snapshot();
            guard.save()?;
            Ok(snapshot)
        })() {
            let _ = app.emit("state-changed", snapshot);
        }
    });
}

fn fullscreen_quiet_hint(app: &AppHandle, event: &DesktopEvent) {
    let body = match event {
        DesktopEvent::QuietStand => {
            "全屏勿扰：久坐提醒已保留，退出全屏后补提醒 / Reminder deferred"
        }
        DesktopEvent::QuietCup => {
            "全屏勿扰：喝水提醒已保留，退出全屏后补提醒 / Water reminder deferred"
        }
        DesktopEvent::Event(_) => return,
    };
    if let Some(balloon) = app.try_state::<Balloon>() {
        balloon.show("Reminder4Health", body);
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示挂件", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "toggle-pause", "暂停/恢复", true, None::<&str>)?;
    let summary = MenuItem::with_id(app, "summary", "本周小结 / This week", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &summary, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .tooltip("Reminder4Health 久坐与喝水提醒")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                show_main(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "summary" => show_summary(app),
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

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn show_summary(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("summary") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// 打开设置面板：独立窗口，定位在挂件旁边的空余位置，不遮挡挂件。
#[tauri::command]
fn open_settings(app: AppHandle) -> Result<(), String> {
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let pos = main.outer_position().map_err(|e| e.to_string())?;
    let size = main.outer_size().map_err(|e| e.to_string())?;
    let monitor = main
        .current_monitor()
        .map_err(|e| e.to_string())?
        .or(main.primary_monitor().map_err(|e| e.to_string())?)
        .ok_or_else(|| "no monitor".to_string())?;
    let wa = monitor.work_area();
    let scale = monitor.scale_factor();
    let window = app
        .get_webview_window("settings")
        .ok_or_else(|| "settings window not found".to_string())?;
    // 用面板窗口的真实外框尺寸定位（含标题栏装饰），避免按逻辑尺寸估算出现重叠。
    let panel_size = window.outer_size().map_err(|e| e.to_string())?;
    // 跟随挂件：优先上方，空间不足时依次下方、左侧、右侧，再就近钳制。
    let gap = (12.0 * scale).round() as i32;
    let (x, y) = layout::panel_position(
        (pos.x, pos.y, size.width, size.height),
        (panel_size.width, panel_size.height),
        (wa.position.x, wa.position.y, wa.size.width, wa.size.height),
        gap,
    );
    // 最小化状态的窗口 show 不会自动还原，先取消最小化再显示。
    let _ = window.unminimize();
    // 尺寸和坐标系都是物理像素，直接用 PhysicalPosition 定位。
    window
        .set_position(tauri::PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn close_settings(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.hide();
    }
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

fn tick_once(
    shared: &Shared,
    now: i64,
    input: Option<InputActivity>,
    fullscreen: bool,
) -> Option<(Vec<DesktopEvent>, PersistedState, bool)> {
    let mut guard = shared.lock().ok()?;
    let before = guard.timer.snapshot().runtime;
    let desktop_events = tick_with_desktop(&mut guard.timer, now, input, fullscreen);
    let changed = before != guard.timer.snapshot().runtime;
    guard.ticks_since_save += 1;
    let saved = changed || guard.ticks_since_save >= SAVE_EVERY_TICKS;
    if saved {
        guard.ticks_since_save = 0;
        let _ = guard.save();
    }
    Some((desktop_events, guard.timer.snapshot(), saved))
}

fn spawn_ticker(app: AppHandle) {
    std::thread::spawn(move || {
        let mut input = InputMonitor::default();
        let balloon = Balloon::new();
        if let Some(balloon) = balloon {
            // 气泡通道只承载勿扰提示，图标保持隐藏。
            let _ = app.manage(balloon);
        }
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = now_ms();
            let fullscreen = fullscreen_active();
            let Some((events, snapshot, saved)) =
                tick_once(&app.state::<Shared>(), now, input.sample(), fullscreen)
            else {
                continue;
            };
            if fullscreen && snapshot.settings.fullscreen_dnd {
                // 勿扰只抑制提醒出口；计时与自动离座事件照常通知前端。
                for event in &events {
                    if let Some(event) = event.event() {
                        if event != Event::ReminderHide {
                            continue;
                        }
                        let _ = app.emit("timer-event", event.name());
                    } else {
                        fullscreen_quiet_hint(&app, event);
                    }
                }
                if !events.is_empty() || saved {
                    let _ = app.emit("state-changed", &snapshot);
                }
            } else if !events.is_empty() || saved {
                let normal: Vec<Event> = events.iter().filter_map(|e| e.event()).collect();
                after_change(&app, &normal, &snapshot);
            }
        }
    });
}

/// 拖动结束后检测窗口是否靠近当前显示器工作区四角，靠近则贴角。
/// startDragging 异步返回，无法在 Promise 结束时判断拖动结束，因此用轮询等待静止且左键松开。
fn spawn_snap_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(60));
        if !SNAP_PENDING.load(Ordering::Acquire) {
            continue;
        }
        let last = LAST_MOVE_MS.load(Ordering::Relaxed);
        if (now_ms() as u64).saturating_sub(last) < SNAP_SETTLE_MS || left_button_down() {
            continue;
        }
        if !SNAP_PENDING.swap(false, Ordering::AcqRel) {
            continue;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = snap_main_window(&handle, &window);
            }
        });
    });
}

#[cfg(windows)]
fn left_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(i32::from(VK_LBUTTON)) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn left_button_down() -> bool {
    false
}

fn snap_main_window(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let pos = window.outer_position()?;
    let size = window.outer_size()?;
    let center = (pos.x + size.width as i32 / 2, pos.y + size.height as i32 / 2);
    let Some(work) = work_area_for(window, center) else {
        return Ok(());
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let threshold = (SNAP_THRESHOLD_LOGICAL * scale).round() as i32;
    let Some((x, y)) = layout::snap_to_corner(
        (pos.x, pos.y),
        (size.width, size.height),
        work,
        threshold,
    ) else {
        return Ok(());
    };
    if pos.x == x && pos.y == y {
        return Ok(());
    }
    suppress_moved_persist(500);
    window.set_position(PhysicalPosition::new(x, y))?;
    let corner = (x + size.width as i32, y + size.height as i32);
    persist_pos(app, window, corner);
    Ok(())
}

fn persist_pos(app: &AppHandle, window: &WebviewWindow, corner: (i32, i32)) {
    // 首次放置（存档还没有 pos）不钳制：右下角锚点贴在工作区边缘外，会被钳回(0,0)。
    let first_place = app
        .try_state::<Shared>()
        .and_then(|shared| shared.lock().ok().map(|guard| guard.timer.snapshot().pos))
        .is_none();
    let corner = if first_place {
        corner
    } else {
        match work_area_for(window, corner) {
            Some(work) => layout::clamp_corner(corner, work),
            None => corner,
        }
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
    // 取挂件当前所在显示器（首次启动即主显示器），避免多屏时按主屏坐标放到左上角。
    let monitor = window
        .current_monitor()?
        .or(window.primary_monitor()?);
    let Some(monitor) = monitor else {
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

/// 文字提示自动消失，或点击后打开挂件。
#[tauri::command]
fn hide_toast(app: AppHandle) {
    hide_toast_window(&app);
}

#[tauri::command]
fn open_from_toast(app: AppHandle) {
    hide_toast_window(&app);
    show_main(&app);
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
    let (snapshot, was_mini, goal, scale, normal) = {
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
        let scale = snapshot.settings.scale;
        guard.save()?;
        (snapshot, was_mini, goal, scale, normal)
    };
    if let Some(outer) = normal {
        if let Ok(mut guard) = shared.lock() {
            guard.normal_outer = Some(outer);
        }
        let (width, height) = layout::mini_size(goal, scale);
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

/// 悬停 × 按钮：按 close_action 设置决定隐藏到托盘还是退出。
/// 退出前先保存一次存档，保证当天进度不丢。
#[tauri::command]
fn close_from_button(app: AppHandle, shared: State<'_, Shared>) -> Result<(), String> {
    let action = {
        let guard = shared.lock().map_err(|err| err.to_string())?;
        let _ = guard.save();
        guard.timer.snapshot().settings.close_action
    };
    if let Some(window) = app.get_webview_window("main") {
        match action {
            CloseAction::Hide => {
                let _ = window.hide();
            }
            CloseAction::Quit => app.exit(0),
        }
    }
    Ok(())
}

#[tauri::command]
fn history_report(shared: State<'_, Shared>) -> Result<HistoryReport, String> {
    let guard = shared.lock().map_err(|err| err.to_string())?;
    let snapshot = guard.timer.snapshot();
    Ok(history::report(
        now_ms(),
        &snapshot.day,
        &snapshot.history,
        &snapshot.settings,
    ))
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
