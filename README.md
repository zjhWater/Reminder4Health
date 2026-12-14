# Reminder4Health

English | [中文](README.zh.md)

**A stand-up and water reminder widget for the Windows desktop.** A pixel worker sits at a computer: every 30 minutes it asks you to stand up, and the water cup fills from your desk time — click it to log a glass.

> Repository: <https://github.com/zjhWater/Reminder4Health> · standalone desktop app (Tauri v2) · not a DSH plugin · MIT

## What it solves

- **Losing track of time while sitting**: on schedule the worker stands up, shows a reminder card and chimes, and sends a Windows notification.
- **Not drinking enough water**: the cup fills while you sit, one glass every 60 minutes; a full cup grows and chimes.
- **Not wanting chat noise**: no messages, no background agents, no model calls, no network, no tokens. Everything happens in the widget.

This is a **desktop reminder, not a system alarm or health tracker**: keyboard/mouse idle time only estimates absence, not whether you actually stood up (reading or watching a video may count as away). It does not measure real water intake. The water goal is a habit nudge, not medical advice.

## Features

- **Stand-up reminders**: every 30 minutes by default (5–180 adjustable); acknowledge, snooze 5 minutes, or pause for the day.
- **Water log**: 8 cups a day by default (1–20 adjustable); one cup per 60 minutes of desk time, independent of the stand-up timer.
- **Work log**: desk time is accumulated for the day and cleared on shutdown or at midnight.
- **Mini cup bar**: collapse the scene into a row of cups; the mini layout is persisted across restarts.
- **Background & language**: a soft, dark, rounded backplate behind the full scene; live background opacity from 0–100%, default 50% (0% is fully transparent). The mini cup bar stays background-free. Borderless, always on top, draggable with snapping to screen corners, and scroll-to-zoom; Chinese/English following the system language.
- **Stable settings panel**: anchored to the window's top-right; window size stays fixed while settings are open, so continuous size-slider dragging cannot move the panel. Closing settings fits the window to the new scene size.
- **Smart away**: enabled by default; 2 minutes of keyboard/mouse inactivity marks you away (1–10 minutes adjustable), and new input brings you back with a fresh stand-up interval. Work and water timers stop while the session is locked.
- **Tray resident**: closing the window only hides it — timers and reminders keep running. Tray menu: show widget, pause/resume, quit. The hover × button hides to tray by default and can be set to quit in settings.
- **Launch at login**: one switch in settings; the widget appears at the bottom-right after you sign in to Windows.
- **System notifications**: scheduled reminders also go to the Windows notification center (can be muted in Windows settings). If the widget is hidden and Windows notifications are switched off or filtered, a separate text prompt appears without opening the widget; click it to open the widget.
- **Fullscreen do not disturb**: on by default. While a foreground app is fullscreen, cards, system notifications and chimes are suppressed; a tray balloon is used instead. After leaving fullscreen, stand-up and full-cup reminders are each released at most once, without a burst of repeats.
- **Quiet pixel gestures**: a short lean–push–stretch on reminders, a 1.4-second sip on cup clicks, and one small full-cup celebration. Long sitting gradually lowers the head and body, with occasional eye rubbing. The monitor distinguishes work from rest; nights only add a subtle warm tint.
- **Idle gestures**: a pen twirl or a glance at the phone every 3–8 minutes while working, on by default and optional in settings. New motion respects reduced-motion preferences; the mini cup bar does not play scene gestures.
- **Log a full cup directly**: the full-cup card offers “I drank a cup” and “Got it”; the Windows notification also has an “I drank a cup” action.
- **Weekly summary**: the tray menu shows daily cups, goal streak and total desk time for this week. Only the last 90 days of aggregates are stored — no keystrokes or window titles.

## Differences from the DSH plugin

This project (Reminder4Health) and the DSH plugin (BigWater4Workers) are **two independent projects**. The UI and timing rules are shared, but:

| | Reminder4Health | DSH plugin |
| --- | --- | --- |
| Form | Standalone Windows app with tray | In-page widget inside DSH desktop |
| Closing the window | Hides to tray, **keeps reminding** | Reminders stop when the page closes |
| Real quit | Tray menu → Quit | Close the DSH page |
| System notifications | Yes (Windows notification center) | No |
| Save file | `%APPDATA%\Reminder4Health\state.json` | `localStorage` + `~/.dsh/`, **not shared** |
| Launch at login | Built in | Follows the host |
| Snapping / mirroring | Screen corners | Screen edges and horizontal mirror |
| Mini cup bar position | Bottom of the widget window | Follows the input box |

## Install

**Installer (recommended)**: run `Reminder4Health_0.1.0_x64-setup.exe`.

- Installs per user; no administrator rights needed by default.
- Uses the system WebView2 runtime (bundled with Windows 10/11).
- The installer is not code-signed, so SmartScreen may warn on first run: More info → Run anyway.

**Build from source**:

1. Install [Rust](https://rustup.rs/) (stable, MSVC toolchain).
2. Install Visual Studio 2022 Build Tools with the “Desktop development with C++” workload.
3. Install the Tauri CLI: `cargo install tauri-cli --version "^2"`.
4. Run `cargo tauri build` in `src-tauri`; artifacts appear in `src-tauri/target/release/` and `src-tauri/target/release/bundle/nsis/`.

## First run

1. **Start**: the worker starts with legs up and a dark monitor, badge “Off”. Click the monitor to start timing — this is the widget's own state, not your PC's power.
2. **Activity**: when due, the worker stands and offers “I stood up!” (restart timing) or “In 5 minutes”.
3. **Away**: click the worker to leave; click the empty chair to come back. Desk time stops while away; water progress is kept.
4. **Water**: click the cup on the desk to log a glass and reset the fill. Logging early is fine; this is manual tracking, not a measurement.
5. **Done for the day**: click the monitor again to stop reminders and keep the totals. **Starting again the same day also clears totals**, no need to wait until tomorrow.

Every new calendar day clears the day progress and returns the full widget to the off state. There is no automatic work-schedule detection.

## Cheat sheet

| Action | Result |
| --- | --- |
| Click the monitor | Start / shut down |
| Click the worker / empty chair | Leave / come back |
| Click the cup on the desk | Drinks +1 and refill; the full widget can exceed the goal |
| Hover, then the three-bar button | Open settings |
| Hover, then the “×” button | Hide to tray by default (configurable to quit); timers keep running while hidden |
| Hover, then the “—” button | Collapse to the mini cup bar; unavailable when water reminders are off |
| Drag anywhere | Move the widget (needs >4px, so clicks still work); snaps to the nearest screen corner on release when close |
| Hover the worker and scroll | Zoom 5% per step |
| Esc / click outside | Close the card or panel; closing the card does not acknowledge |
| Reminder card “Not today” | Pause stand-up reminders until midnight; **water and work log keep running** |
| Tray menu | Show widget / Pause·Resume / Weekly summary / Quit |
| Double-click the tray icon | Show and focus the widget |
| Full-cup card “I drank a cup” | Log a cup and refill |
| Full-cup card “Got it” | Dismiss this prompt; the 10-minute retry still reminds |

The badge only reads “Working / Away / Off”. While paused the pose still looks like “Off” but the monitor is on; check the tooltip or settings panel.

## Settings

| Setting | Default | Range / behavior |
| --- | --- | --- |
| Language | Follow system | `zh*` → Chinese, otherwise English; can be forced |
| Remind every | 30 min | 5–180 min; restart timing on power-on, return, or acknowledge |
| Sound / volume | On / 70% | 0–100%; interact with the window once so WebAudio is allowed to play |
| Water / goal | On / 8 cups | 1–20; the goal only affects display and cup count, not the 60-minute fill rate |
| Work log | Shown | Hiding only hides the stats; accumulation continues |
| Launch at login | Off | Registers the current exe under `HKCU` Run; toggle again after moving/renaming the exe |
| Background opacity (`bgOpacity`) | 50% | 0–100%; 0% fully transparent, 100% opaque; full scene only; applied live and saved |
| Smart away (`smartAway`) | On | Idle means away, new input returns; manual away still requires clicking the chair; locking still pauses timing when this switch is off |
| Idle threshold (`awayIdleMinutes`) | 2 min | 1–10 min; shown while smart away is enabled |
| × button (`closeAction`) | Hide to tray | Hide to tray or quit; the daily state is saved before quitting |
| Do not disturb in fullscreen (`fullscreenDnd`) | On | No cards, notifications or chimes while a fullscreen app is in the foreground; each reminder is released at most once after leaving |
| Idle gestures (`idleActions`) | On | A pen twirl or phone glance every 3–8 minutes while working; suppressed while away, during cards, in mini mode, and with reduced motion |
| Size | 100% | 50%–300%; the scroll wheel works too; preview while settings are open, resize the window after closing settings |
| Badge size | 32px | 20–48px; affects the status badge under the worker |

## Timing rules

- The stand-up card stays for 60 seconds. If not acknowledged, one retry fires 10 minutes later, then normal intervals resume.
- “In 5 minutes” only reschedules the stand-up reminder; changing the water goal or language does not reset it.
- A full cup chimes; after 10 minutes it chimes again each cycle while ignored. It stays quiet while away and may chime on return.
- Every second, Windows `GetLastInputInfo` provides idle duration and a session query checks locking. No keystrokes or mouse paths are recorded. Automatic and manual absence use the same away state: water progress is kept, filling and reminders stop while away. Automatic-away provenance is saved so input can still restore the session after a restart.
- The background tick runs every second; the desktop app is not throttled like browser tabs.
- If a stand-up reminder is missed by more than 5 minutes it is quietly rescheduled. Gaps of 2 minutes or more between ticks (sleep/hibernate) do not count toward desk time or the cup.

## Mini mode

“—” collapses, “+” expands. Mini mode **never shows the stand-up card** and uses the same smart-away detection: timers pause while away or locked and resume on input. The mini cup bar always stays transparent, without the full scene's background backplate.

- Grey cups are upcoming; the blue water is the current cup. Within 5 minutes of filling, the cup grows from 1× to 2×.
- Click the current cup to log; **clicking cup N logs all unlogged cups before it**. Logged cups cannot be undone.
- Once the goal is reached the cups dim and full-cup chimes stop in mini mode; the full widget can still log more.
- **Mini mode is persisted**: after a restart it is still the cup bar; expand to return to the full size.

## Data & privacy

Everything stays on your PC. No uploads, no telemetry. One save file:

| Location | Contents |
| --- | --- |
| `%APPDATA%\Reminder4Health\state.json` | Settings, window position, daily work/water progress, power and mini state, and the last 90 days of daily aggregates (desk time, cups, stand-ups) |

- A corrupt save is backed up as `state.json.corrupt-<timestamp>` and replaced with defaults.
- Uninstalling does not delete the save; remove the file manually for a clean slate.
- Early development builds kept the save in `%APPDATA%\bigwater-desktop`; copy its `state.json` into `%APPDATA%\Reminder4Health` to keep the old progress.
- Windows notifications are handled locally; you can turn them off in Windows Settings → Notifications.
- Daily aggregates store only totals (desk milliseconds, cups, stand-up acknowledgements) — never keystrokes, window titles or other private details. They are archived at midnight and kept for at most 90 days.

## Troubleshooting

| Symptom | Check first |
| --- | --- |
| Widget not visible | Tray icon → Show widget; with multiple monitors it may sit on another screen's bottom-right |
| Worker stays “Off” | Click the monitor to power on; a paused “Off” pose can be resumed from settings |
| Water works but no stand-up reminders | Probably mini mode; click “+” to expand |
| Window ends up off-screen | Restarting the app clamps it back into the current monitor's work area; otherwise remove `pos` from `state.json` |
| No chime | Click the window once (audio policy), check sound switch/volume/system mute; cards and notifications still work |
| No system notification | Focus Assist / notification settings may filter it; the in-app text prompt still appears when the widget is hidden |
| No reminders in fullscreen | That is fullscreen do-not-disturb: stand-up and full-cup reminders are each released once after leaving; the tray balloon can also be filtered by Focus Assist |
| No auto-start | Ensure the setting is on; toggle it again after moving the exe |
| SmartScreen warning | The installer is unsigned: More info → Run anyway |
| Save was reset | Look for a `state.json.corrupt-*` backup in the same folder |

## License

[MIT](LICENSE) © 2026 zjhWater
