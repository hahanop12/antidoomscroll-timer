// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod native_host;
mod server;
mod timer;

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use config::{Config, ConfigStore};
use timer::{Finished, StartParams, Timer, TimerState};

const STATE_EVENT: &str = "timer-state";
const TRAY_ID: &str = "main";
const AUTOSTART_ARG: &str = "--autostart";

struct Core {
    timer: Mutex<Timer>,
    config: ConfigStore,
}

/// Runs `f` on the timer, sends the new state to the UI and starts the
/// actions if the run ended with `time` or `limit`.
fn update(app: &AppHandle, f: impl FnOnce(&mut Timer, Instant) -> Option<Finished>) -> TimerState {
    let core = app.state::<Core>();
    let (finished, state) = {
        let mut timer = core.timer.lock().unwrap();
        let now = Instant::now();
        let finished = f(&mut timer, now);
        (finished, timer.state(now))
    };
    emit_state(app, &state);
    if let Some(Finished {
        reason,
        actions: Some(actions),
    }) = finished
    {
        eprintln!("[timer] ended: {reason:?}");
        thread::spawn(move || {
            thread::sleep(actions::DELAY);
            actions::run(actions, &actions::SystemActions);
        });
    }
    state
}

fn emit_state(app: &AppHandle, state: &TimerState) {
    let _ = app.emit(STATE_EVENT, state);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let text = state.running.then(|| {
            let s = state.time_left;
            format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
        });
        // macOS shows the countdown next to the menu-bar icon.
        #[cfg(target_os = "macos")]
        let _ = tray.set_title(text.as_deref());
        let tooltip = match &text {
            Some(t) => format!("Anti-Doomscroll Timer – {t}"),
            None => "Anti-Doomscroll Timer".into(),
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

/// Ends the run when the time is up and sends the state once a second.
fn spawn_ticker(app: AppHandle) {
    thread::spawn(move || {
        let mut last: Option<TimerState> = None;
        let mut last_sent = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(200));
            let core = app.state::<Core>();
            let (finished, state) = {
                let mut timer = core.timer.lock().unwrap();
                let now = Instant::now();
                (timer.tick(now), timer.state(now))
            };
            if finished.is_some() {
                // Rare path: let `update` emit and start the actions.
                last = Some(update(&app, |_, _| finished));
                last_sent = Instant::now();
            } else if last.as_ref() != Some(&state) || last_sent.elapsed() >= Duration::from_secs(1) {
                emit_state(&app, &state);
                last = Some(state);
                last_sent = Instant::now();
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Commands for the UI
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_config(core: State<Core>) -> Config {
    core.config.load()
}

#[tauri::command]
fn save_config(app: AppHandle, core: State<Core>, config: Value) -> Result<Config, String> {
    let saved = core.config.save(&config).map_err(|e| e.to_string())?;
    apply_config(&app, &saved);
    Ok(saved)
}

#[tauri::command]
fn get_state(core: State<Core>) -> TimerState {
    core.timer.lock().unwrap().state(Instant::now())
}

#[tauri::command]
fn start(app: AppHandle, core: State<Core>, settings: Option<Value>) -> Result<TimerState, String> {
    let config = match settings {
        Some(settings) => core.config.save(&settings).map_err(|e| e.to_string())?,
        None => core.config.load(),
    };
    apply_config(&app, &config);
    let params = StartParams {
        minutes: config.time_limit,
        video_limit: config.video_limit,
        actions: timer::Actions {
            close_browser: config.close_browser,
            standby: config.standby,
        },
    };
    Ok(update(&app, |timer, now| {
        timer.start(params, now);
        None
    }))
}

#[tauri::command]
fn stop(app: AppHandle) -> TimerState {
    update(&app, |timer, now| timer.stop(now))
}

// ---------------------------------------------------------------------------
// Window, tray and settings that live outside the web view
// ---------------------------------------------------------------------------

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn tray_labels(language: &str) -> (&'static str, &'static str) {
    match language {
        "DE" => ("Öffnen", "Beenden"),
        "FR" => ("Ouvrir", "Quitter"),
        "ZH" => ("打开", "退出"),
        "RU" => ("Открыть", "Выйти"),
        _ => ("Open", "Quit"),
    }
}

fn tray_menu(app: &AppHandle, language: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let (open, quit) = tray_labels(language);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", open, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", quit, true, None::<&str>)?,
        ],
    )
}

fn build_tray(app: &AppHandle, language: &str) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Anti-Doomscroll Timer")
        .menu(&tray_menu(app, language)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Applies the settings that are not part of the web view: tray language,
/// window background and start at login.
fn apply_config(app: &AppHandle, config: &Config) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), tray_menu(app, &config.language)) {
        let _ = tray.set_menu(Some(menu));
    }
    if let Some(window) = app.get_webview_window("main") {
        let dark = match config.theme.as_str() {
            "light" => false,
            "dark" => true,
            _ => window.theme().map(|t| t == tauri::Theme::Dark).unwrap_or(true),
        };
        let color = if dark {
            tauri::window::Color(0x24, 0x24, 0x24, 0xff)
        } else {
            tauri::window::Color(0xf2, 0xf2, 0xf4, 0xff)
        };
        let _ = window.set_background_color(Some(color));
    }
    sync_autostart(app, config.autostart);
}

fn sync_autostart(app: &AppHandle, wanted: bool) {
    // A debug build would register target/debug/… as login item.
    if cfg!(debug_assertions) {
        return;
    }
    let launcher = app.autolaunch();
    // enable() is written again at every start so the entry follows the app
    // when it was moved or updated; an old entry may point to a stale path.
    let result = if wanted {
        launcher.enable()
    } else if launcher.is_enabled().unwrap_or(false) {
        launcher.disable()
    } else {
        Ok(())
    };
    if let Err(e) = result {
        eprintln!("[autostart] {e}");
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let config_path = app.path().app_config_dir()?.join("config.json");
    let store = ConfigStore::new(config_path);
    let config = store.load();
    app.manage(Core {
        timer: Mutex::new(Timer::new(Instant::now())),
        config: store,
    });

    // The single-instance plugin already ended a second copy of this app, so a
    // taken port means another program uses it.
    let listener = match server::bind() {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("[server] cannot listen on 127.0.0.1:{}: {e}", server::PORT);
            let exit = handle.clone();
            handle
                .dialog()
                .message(format!(
                    "Port {} on 127.0.0.1 is already in use by another program ({e}).\n\n\
                     The browser extension cannot reach the app. Close that program and start the app again.",
                    server::PORT
                ))
                .title("Anti-Doomscroll Timer")
                .kind(MessageDialogKind::Error)
                .show(move |_| exit.exit(1));
            return Ok(());
        }
    };
    let url_app = handle.clone();
    server::serve(listener, move |url| {
        let state = update(&url_app, |timer, now| match timer.handle_url(&url, now) {
            timer::UrlOutcome::Ended(finished) => Some(finished),
            outcome => {
                eprintln!("[server] {outcome:?}");
                None
            }
        });
        eprintln!("[timer] videos {}/{}", state.video_count, state.video_limit);
    });
    spawn_ticker(handle.clone());

    // Debug builds only: start a run at launch, for tests without clicking.
    #[cfg(debug_assertions)]
    if std::env::var_os("ADT_DEV_START").is_some() {
        let _ = start(handle.clone(), handle.state::<Core>(), None);
    }

    // Register adt-host with the browsers.
    let home = app.path().home_dir()?;
    let data_dir = app.path().app_data_dir()?;
    thread::spawn(move || match native_host::install(&home, &data_dir) {
        Ok(written) => {
            for path in written {
                eprintln!("[native-host] wrote {}", path.display());
            }
        }
        Err(e) => eprintln!("[native-host] setup failed: {e}"),
    });

    build_tray(&handle, &config.language)?;
    apply_config(&handle, &config);

    // Started at login: stay in the tray until the user opens the window.
    if !std::env::args().any(|a| a == AUTOSTART_ARG) {
        show_main(&handle);
    }
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        // Must be the first plugin: a second start only shows this window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![get_config, save_config, get_state, start, stop])
        .on_window_event(|window, event| {
            // Closing the window keeps the app running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("error while building the app");

    app.run(|app, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            show_main(app);
        }
        let _ = (app, event);
    });
}
