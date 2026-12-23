#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod config;
mod i18n;
mod process;
mod runtime;
mod tray;
mod update;
mod ui;
mod winutil;

use config::{AppConfig, Paths};
use process::{Backend, BackendCommand};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use update::{AvailableUpdates, UpdateStatus, APP_CURRENT_VERSION};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

static LOG_FILE: OnceLock<Mutex<std::fs::File>> = OnceLock::new();

pub fn init_log(paths: &Paths) {
    let _ = paths.ensure();
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths.app_log())
        .ok();
    if let Some(file) = file {
        let _ = LOG_FILE.set(Mutex::new(file));
    }
    log_line("================ TgBotBridge started ================");
}

pub fn log_line(msg: &str) {
    let line = format!("[{}] {}\n", timestamp(), msg);
    if let Some(lock) = LOG_FILE.get() {
        if let Ok(mut file) = lock.lock() {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }
    #[cfg(debug_assertions)]
    eprint!("{line}");
}

pub fn timestamp() -> String {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }
}

fn main() {
    let paths = Paths::discover();
    let _ = paths.ensure();
    init_log(&paths);
    std::panic::set_hook(Box::new(|info| {
        log_line(&format!("PANIC: {info}"));
    }));

    let cfg = AppConfig::load(&paths);
    i18n::set_language(&cfg.general.language);

    if let Err(err) = runtime::ensure_runtime(&paths) {
        log_line(&format!("Runtime error: {err}"));
        winutil::message_box(i18n::tr("TgBotBridge — ошибка", "TgBotBridge — error"), &err, true);
        return;
    }

    if !winutil::acquire_single_instance() {
        winutil::message_box(
            "TgBotBridge",
            i18n::tr(
                "Программа уже запущена.\n\nНайдите окно TgBotBridge на панели задач\n\
                 или завершите работающий экземпляр.",
                "The application is already running.\n\nFind the TgBotBridge window on the taskbar\n\
                 or terminate the running instance.",
            ),
            false,
        );
        return;
    }

    if !paths.config_file().exists() {
        let _ = cfg.save(&paths);
    }

    let shared = Arc::new(RwLock::new(cfg.clone()));
    let update_status = Arc::new(Mutex::new(UpdateStatus::default()));
    let updates = Arc::new(Mutex::new(AvailableUpdates {
        app_current: APP_CURRENT_VERSION.to_string(),
        tgws_current: cfg.components.tgws_version.clone(),
        ..Default::default()
    }));

    let backend = Backend::start(paths.clone(), shared.clone(), update_status.clone());
    backend.send(BackendCommand::Start);

    let app = ui::GuiApp::new(
        paths,
        shared,
        backend,
        updates,
        update_status,
    );

    let start_in_tray = cfg.general.start_in_tray;
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 760.0])
        .with_min_inner_size([920.0, 600.0])
        .with_visible(!start_in_tray)
        .with_title("TgBotBridge — Telegram Bot API → MTProto");

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let result = eframe::run_native(
        "TgBotBridge",
        options,
        Box::new(|cc| Ok(Box::new(app.with_context(cc)))),
    );
    if let Err(err) = result {
        log_line(&format!("GUI error: {err}"));
        winutil::message_box(
            i18n::tr("TgBotBridge — ошибка", "TgBotBridge — error"),
            &format!("GUI error: {err}"),
            true,
        );
    }
}
