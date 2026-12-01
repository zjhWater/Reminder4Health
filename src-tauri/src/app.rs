use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

use crate::engine::{now_ms, Event, PersistedState, Settings, Storage, Timer};

pub struct AppInner {
    timer: Timer,
    storage: Storage,
    ticks_since_save: u32,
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

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let storage = Storage::new(Storage::default_path());
            let load = storage.load();
            if let Some(issue) = &load.issue {
                eprintln!("[bigwater] {issue}");
            }
            let timer = Timer::new(load.state, now_ms());
            app.manage(Shared::new(AppInner {
                timer,
                storage,
                ticks_since_save: 0,
            }));
            build_tray(app.handle())?;
            spawn_ticker(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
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
            set_mini
        ])
        .run(tauri::generate_context!())
        .expect("failed to run bigwater-desktop");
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
        .tooltip("BigWater 久坐与喝水提醒")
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
    apply(&app, shared, move |timer| timer.update_settings(settings, now))
}

#[tauri::command]
fn set_mini(app: AppHandle, shared: State<'_, Shared>, mini: bool) -> Result<PersistedState, String> {
    apply(&app, shared, move |timer| {
        timer.set_mini(mini);
        Vec::new()
    })
}
