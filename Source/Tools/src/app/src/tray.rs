use crate::process::BackendCommand;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, EnumWindows, GetCursorPos, GetMessageW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, LoadIconW,
    PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow,
    TrackPopupMenu, TranslateMessage, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE, SW_SHOW,
    TPM_NONOTIFY, TPM_RETURNCMD, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_RBUTTONUP, WNDCLASSW,
};

const TRAY_ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const WM_TRAY_CLOSE: u32 = WM_APP + 2;
const MENU_TOGGLE: usize = 100;
const MENU_SETTINGS: usize = 101;
const MENU_STOP: usize = 102;
const MENU_EXIT: usize = 103;

#[derive(Clone, Copy, Debug)]
pub enum TrayEvent {
    ShowSettings,
    StopServices,
    Exit,
    WindowShown,
    WindowHidden,
}

struct TrayCtx {
    event_tx: Mutex<Sender<TrayEvent>>,
    backend_tx: Mutex<Sender<BackendCommand>>,
    main_hwnd: AtomicIsize,
    tray_hwnd: AtomicIsize,
    force_exit: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    desired_visible: Arc<AtomicBool>,
}

static CTX: OnceLock<Arc<TrayCtx>> = OnceLock::new();

pub struct Tray {
    pub rx: Receiver<TrayEvent>,
    pub ready: Arc<AtomicBool>,
    pub force_exit: Arc<AtomicBool>,
    pub desired_visible: Arc<AtomicBool>,
    main_hwnd: Arc<AtomicIsize>,
    tray_hwnd: Arc<AtomicIsize>,
    join: Option<JoinHandle<()>>,
}

impl Tray {
    pub fn start(backend_tx: Sender<BackendCommand>, start_hidden: bool) -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        let force_exit = Arc::new(AtomicBool::new(false));
        let desired_visible = Arc::new(AtomicBool::new(!start_hidden));
        let main_hwnd = Arc::new(AtomicIsize::new(0));
        let tray_hwnd = Arc::new(AtomicIsize::new(0));
        let ctx = Arc::new(TrayCtx {
            event_tx: Mutex::new(event_tx),
            backend_tx: Mutex::new(backend_tx),
            main_hwnd: AtomicIsize::new(0),
            tray_hwnd: AtomicIsize::new(0),
            force_exit: force_exit.clone(),
            ready: ready.clone(),
            desired_visible: desired_visible.clone(),
        });
        let _ = CTX.set(ctx.clone());
        let ctx_thread = ctx.clone();
        let main_thread = main_hwnd.clone();
        let tray_thread = tray_hwnd.clone();

        let join = std::thread::Builder::new()
            .name("tray-icon".into())
            .spawn(move || {
                // Wait for the eframe window to appear.
                let mut main = 0isize;
                for _ in 0..100 {
                    main = find_main_window();
                    if main != 0 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                ctx_thread.main_hwnd.store(main, Ordering::SeqCst);
                main_thread.store(main, Ordering::SeqCst);

                // Independent watchdog: keeps the window hidden while the tray
                // says it should be hidden. This does not depend on the egui
                // update loop, so "start in tray" and close-to-tray work even
                // when the window is not being repainted.
                {
                    let main = main_thread.clone();
                    let desired = ctx_thread.desired_visible.clone();
                    std::thread::spawn(move || loop {
                        std::thread::sleep(Duration::from_millis(250));
                        if !desired.load(Ordering::SeqCst) {
                            let hwnd = main.load(Ordering::SeqCst);
                            if hwnd != 0 {
                                unsafe {
                                    ShowWindow(hwnd as HWND, SW_HIDE);
                                }
                            }
                        }
                    });
                }

                unsafe {
                    let hinstance = GetModuleHandleW(std::ptr::null());
                    let class_name = to_wide("TgBotBridgeTrayWnd");
                    let wc = WNDCLASSW {
                        style: 0,
                        lpfnWndProc: Some(wndproc),
                        cbClsExtra: 0,
                        cbWndExtra: 0,
                        hInstance: hinstance,
                        hIcon: std::ptr::null_mut(),
                        hCursor: std::ptr::null_mut(),
                        hbrBackground: std::ptr::null_mut(),
                        lpszMenuName: std::ptr::null(),
                        lpszClassName: class_name.as_ptr(),
                    };
                    RegisterClassW(&wc);
                    let tray = CreateWindowExW(
                        0,
                        class_name.as_ptr(),
                        to_wide("TgBotBridgeTray").as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        hinstance,
                        std::ptr::null(),
                    );
                    if tray.is_null() {
                        return;
                    }
                    let tray_isize = tray as isize;
                    ctx_thread.tray_hwnd.store(tray_isize, Ordering::SeqCst);
                    tray_thread.store(tray_isize, Ordering::SeqCst);

                    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = tray;
                    nid.uID = TRAY_ID;
                    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                    nid.uCallbackMessage = WM_TRAY;
                    let icon = LoadIconW(hinstance, 1 as *const u16);
                    nid.hIcon = if icon.is_null() {
                        LoadIconW(std::ptr::null_mut(), 32512 as *const u16)
                    } else {
                        icon
                    };
                    let tip = to_wide("TgBotBridge — Telegram Bot API → MTProto");
                    for (i, ch) in tip.iter().take(nid.szTip.len() - 1).enumerate() {
                        nid.szTip[i] = *ch;
                    }
                    if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                        ctx_thread.ready.store(true, Ordering::SeqCst);
                        crate::log_line("Tray icon ready");
                    } else {
                        crate::log_line("Tray icon creation failed");
                    }

                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                }
            })
            .expect("spawn tray thread");

        Self {
            rx: event_rx,
            ready,
            force_exit,
            desired_visible,
            main_hwnd,
            tray_hwnd,
            join: Some(join),
        }
    }

    pub fn hide_window(&self) {
        self.desired_visible.store(false, Ordering::SeqCst);
        let hwnd = self.main_hwnd.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd as HWND, SW_HIDE);
            }
        }
    }

}

impl Drop for Tray {
    fn drop(&mut self) {
        let hwnd = self.tray_hwnd.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
            }
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            let event = lparam as u32;
            match event {
                WM_LBUTTONDBLCLK => toggle_window(),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_TRAY_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn toggle_window() {
    let Some(ctx) = CTX.get() else { return };
    let hwnd = ctx.main_hwnd.load(Ordering::SeqCst);
    if hwnd == 0 {
        return;
    }
    unsafe {
        if IsWindowVisible(hwnd as HWND) != 0 {
            ctx.desired_visible.store(false, Ordering::SeqCst);
            ShowWindow(hwnd as HWND, SW_HIDE);
            let _ = ctx
                .event_tx
                .lock()
                .map(|tx| tx.send(TrayEvent::WindowHidden));
        } else {
            ctx.desired_visible.store(true, Ordering::SeqCst);
            ShowWindow(hwnd as HWND, SW_SHOW);
            SetForegroundWindow(hwnd as HWND);
            let _ = ctx
                .event_tx
                .lock()
                .map(|tx| tx.send(TrayEvent::WindowShown));
        }
    }
}

fn show_menu(hwnd: HWND) {
    let Some(ctx) = CTX.get() else { return };
    let main = ctx.main_hwnd.load(Ordering::SeqCst) as HWND;
    if main.is_null() {
        return;
    }
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let visible = IsWindowVisible(main) != 0;
        let toggle_text = to_wide(if visible {
            crate::i18n::tr("Свернуть окно", "Hide window")
        } else {
            crate::i18n::tr("Восстановить окно", "Show window")
        });
        AppendMenuW(menu, MF_STRING, MENU_TOGGLE, toggle_text.as_ptr());
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_SETTINGS,
            to_wide(crate::i18n::tr("Показать настройки", "Open settings")).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_STOP,
            to_wide(crate::i18n::tr("Остановить службы", "Stop services")).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_EXIT,
            to_wide(crate::i18n::tr("Выход", "Exit")).as_ptr(),
        );

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        ) as usize;
        DestroyMenu(menu);
        PostMessageW(hwnd, 0, 0, 0);

        match cmd {
            MENU_TOGGLE => toggle_window(),
            MENU_SETTINGS => {
                ctx.desired_visible.store(true, Ordering::SeqCst);
                ShowWindow(main, SW_SHOW);
                SetForegroundWindow(main);
                let _ = ctx
                    .event_tx
                    .lock()
                    .map(|tx| tx.send(TrayEvent::ShowSettings));
            }
            MENU_STOP => {
                if let Ok(tx) = ctx.backend_tx.lock() {
                    let _ = tx.send(BackendCommand::Stop);
                }
                let _ = ctx
                    .event_tx
                    .lock()
                    .map(|tx| tx.send(TrayEvent::StopServices));
            }
            MENU_EXIT => {
                ctx.force_exit.store(true, Ordering::SeqCst);
                if let Ok(tx) = ctx.backend_tx.lock() {
                    let _ = tx.send(BackendCommand::Stop);
                }
                let _ = ctx
                    .event_tx
                    .lock()
                    .map(|tx| tx.send(TrayEvent::Exit));
                PostMessageW(main, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn enum_windows(hwnd: HWND, lparam: LPARAM) -> windows_sys::Win32::Foundation::BOOL {
    let data = &mut *(lparam as *mut FindData);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == data.pid {
        let len = GetWindowTextLengthW(hwnd);
        if len > 0 {
            let mut buf = vec![0u16; len as usize + 1];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if copied > 0 {
                let title = String::from_utf16_lossy(&buf[..copied as usize]);
                if title.contains("Telegram Bot API") {
                    data.hwnd = hwnd as isize;
                    return 0;
                }
            }
        }
    }
    1
}

struct FindData {
    pid: u32,
    hwnd: isize,
}

fn find_main_window() -> isize {
    let mut data = FindData {
        pid: std::process::id(),
        hwnd: 0,
    };
    unsafe {
        EnumWindows(Some(enum_windows), &mut data as *mut _ as LPARAM);
    }
    data.hwnd
}

fn to_wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[allow(dead_code)]
fn _void(_: *mut c_void) {}
