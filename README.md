# Reminder4Health

English | [中文](README.zh.md)

**A stand-up and water reminder widget for the Windows desktop.** A pixel worker sits at a computer: every 30 minutes it asks you to stand up, and the water cup fills from your desk time — click it to log a glass.

> Repository: <https://github.com/zjhWater/Reminder4Health> · standalone desktop app (Tauri v2) · not a DSH plugin · MIT

## What it solves

- **Losing track of time while sitting**: on schedule the worker stands up, shows a reminder card and chimes, and sends a Windows notification.
- **Not drinking enough water**: the cup fills while you sit, one glass every 60 minutes; a full cup grows and chimes.
- **Not wanting chat noise**: no messages, no background agents, no model calls, no network, no tokens. Everything happens in the widget.

This is a **desktop reminder, not a system alarm or health tracker**: it cannot tell whether you are actually at the desk, and it does not measure real water intake. The water goal is a habit nudge, not medical advice.

## Features

- **Stand-up reminders**: every 30 minutes by default (5–180 adjustable); acknowledge, snooze 5 minutes, or pause for the day.
- **Water log**: 8 cups a day by default (1–20 adjustable); one cup per 60 minutes of desk time, independent of the stand-up timer.
- **Work log**: desk time is accumulated for the day and cleared on shutdown or at midnight.
- **Mini cup bar**: collapse the scene into a row of cups; the mini layout is persisted across restarts.
- **Look & language**: transparent, borderless, always-on-top window; drag anywhere, scroll to zoom; Chinese/English following the system language.
- **Tray resident**: closing the window only hides it — timers and reminders keep running. Tray menu: show widget, pause/resume, quit.
- **Launch at login**: one switch in settings; the widget appears at the bottom-right after you sign in to Windows.
- **System notifications**: scheduled reminders also go to the Windows notification center (can be muted in Windows settings).
- **Local storage only**: settings, window position and daily progress never leave your PC.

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
| Edge snapping / mirroring | Not supported | Supported |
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
| Hover, then the “—” button | Collapse to the mini cup bar; unavailable when water reminders are off |
| Drag anywhere | Move the widget (needs >4px, so clicks still work) |
| Hover the worker and scroll | Zoom 5% per step |
| Esc / click outside | Close the card or panel; closing the card does not acknowledge |
| Reminder card “Not today” | Pause stand-up reminders until midnight; **water and work log keep running** |
| Tray menu | Show widget / Pause·Resume / Quit |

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
| Size | 100% | 50%–300%; the scroll wheel works too |
| Badge size | 32px | 20–48px; affects the status badge under the worker |

## Timing rules

- The stand-up card stays for 60 seconds. If not acknowledged, one retry fires 10 minutes later, then normal intervals resume.
- “In 5 minutes” only reschedules the stand-up reminder; changing the water goal or language does not reset it.
- A full cup chimes; after 10 minutes it chimes again each cycle while ignored. It stays quiet while away and may chime on return.
- The background tick runs every second; the desktop app is not throttled like browser tabs.
- If a stand-up reminder is missed by more than 5 minutes it is quietly rescheduled. Gaps of 2 minutes or more between ticks (sleep/hibernate) do not count toward desk time or the cup.

## Mini mode

“—” collapses, “+” expands. Mini mode counts as being at the desk, **never shows the stand-up card**, and has no automatic away detection.

- Grey cups are upcoming; the blue water is the current cup. Within 5 minutes of filling, the cup grows from 1× to 2×.
- Click the current cup to log; **clicking cup N logs all unlogged cups before it**. Logged cups cannot be undone.
- Once the goal is reached the cups dim and full-cup chimes stop in mini mode; the full widget can still log more.
- **Mini mode is persisted**: after a restart it is still the cup bar; expand to return to the full size.

## Data & privacy

Everything stays on your PC. No uploads, no telemetry. One save file:

| Location | Contents |
| --- | --- |
| `%APPDATA%\Reminder4Health\state.json` | Settings, window position, daily work/water progress, power and mini state |

- A corrupt save is backed up as `state.json.corrupt-<timestamp>` and replaced with defaults.
- Uninstalling does not delete the save; remove the file manually for a clean slate.
- Early development builds kept the save in `%APPDATA%\bigwater-desktop`; copy its `state.json` into `%APPDATA%\Reminder4Health` to keep the old progress.
- Windows notifications are handled locally; you can turn them off in Windows Settings → Notifications.

## Troubleshooting

| Symptom | Check first |
| --- | --- |
| Widget not visible | Tray icon → Show widget; with multiple monitors it may sit on another screen's bottom-right |
| Worker stays “Off” | Click the monitor to power on; a paused “Off” pose can be resumed from settings |
| Water works but no stand-up reminders | Probably mini mode; click “+” to expand |
| Window ends up off-screen | Restarting the app clamps it back into the current monitor's work area; otherwise remove `pos` from `state.json` |
| No chime | Click the window once (audio policy), check sound switch/volume/system mute; cards and notifications still work |
| No system notification | Focus Assist / notification settings may filter it; the in-widget card is unaffected |
| No auto-start | Ensure the setting is on; toggle it again after moving the exe |
| SmartScreen warning | The installer is unsigned: More info → Run anyway |
| Save was reset | Look for a `state.json.corrupt-*` backup in the same folder |

## License

[MIT](LICENSE) © 2026 zjhWater
