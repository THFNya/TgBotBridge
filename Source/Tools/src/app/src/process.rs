use crate::config::{
    is_hex_secret, parse_dc_ips, parse_domain_list, parse_tokens, AppConfig, Paths,
};
use crate::update::{apply_updates, UpdateOutcome, UpdateStatus};
use std::fs::{self, OpenOptions};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default)]
pub struct RuntimeState {
    pub running: bool,
    pub error: Option<String>,
    pub tgws_pid: Option<u32>,
    pub bot_pid: Option<u32>,
    pub started_at: Option<SystemTime>,
    pub restart_count: u32,
    pub tgws_ready: bool,
    pub bot_ready: bool,
    pub warnings: Vec<String>,
    pub last_action: String,
}

pub struct SharedState {
    inner: Mutex<RuntimeState>,
}

impl SharedState {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(RuntimeState::default()),
        }
    }
    pub fn snapshot(&self) -> RuntimeState {
        self.inner.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn with<R>(&self, f: impl FnOnce(&mut RuntimeState) -> R) -> R {
        let mut guard = self.inner.lock().expect("runtime state poisoned");
        f(&mut guard)
    }
}

struct Job(HANDLE);
unsafe impl Send for Job {}

impl Job {
    fn create() -> std::io::Result<Self> {
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
            {
                let err = std::io::Error::last_os_error();
                CloseHandle(handle);
                return Err(err);
            }
            Ok(Self(handle))
        }
    }

    fn assign(&self, child: &Child) {
        unsafe {
            if AssignProcessToJobObject(self.0, child.as_raw_handle() as HANDLE) == 0 {
                crate::log_line(&format!(
                    "Job assign warning: {}",
                    std::io::Error::last_os_error()
                ));
            }
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub enum BackendCommand {
    Start,
    Stop,
    Restart,
    Apply,
    Update { start_after: bool },
    Shutdown,
}

pub struct Backend {
    pub tx: Sender<BackendCommand>,
    pub state: Arc<SharedState>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Backend {
    pub fn start(
        paths: Paths,
        config: Arc<RwLock<AppConfig>>,
        update_status: Arc<Mutex<UpdateStatus>>,
    ) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let state = Arc::new(SharedState::new());
        let state_thread = state.clone();
        let join = std::thread::Builder::new()
            .name("service-manager".into())
            .spawn(move || {
                manager_loop(paths, config, update_status, rx, state_thread);
            })
            .expect("spawn service manager");
        Self {
            tx,
            state,
            join: Some(join),
        }
    }

    pub fn send(&self, cmd: BackendCommand) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = self.tx.send(BackendCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

struct Managed {
    tgws: Option<Child>,
    botbridge: Option<Child>,
}

impl Managed {
    fn stop(&mut self) {
        self.stop_botbridge();
        if let Some(mut child) = self.tgws.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    fn stop_tgws(&mut self) {
        if let Some(mut child) = self.tgws.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    fn stop_botbridge(&mut self) {
        if let Some(mut child) = self.botbridge.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn manager_loop(
    paths: Paths,
    config: Arc<RwLock<AppConfig>>,
    update_status: Arc<Mutex<UpdateStatus>>,
    rx: Receiver<BackendCommand>,
    state: Arc<SharedState>,
) {
    let job = match Job::create() {
        Ok(job) => job,
        Err(err) => {
            crate::log_line(&format!("Cannot create job object: {err}"));
            return;
        }
    };
    let mut managed = Managed {
        tgws: None,
        botbridge: None,
    };
    let mut desired_running = false;
    let mut next_restart: Option<Instant> = None;
    let mut last_restart = Instant::now() - Duration::from_secs(60);
    let mut restart_count = 0u32;

    loop {
        let cmd = rx.recv_timeout(Duration::from_millis(400));
        let mut do_start = false;
        let mut do_stop = false;
        match cmd {
            Ok(BackendCommand::Start) => {
                desired_running = true;
                do_start = true;
                next_restart = None;
                restart_count = 0;
            }
            Ok(BackendCommand::Stop) => {
                desired_running = false;
                do_stop = true;
                next_restart = None;
            }
            Ok(BackendCommand::Restart) => {
                desired_running = true;
                do_stop = true;
                do_start = true;
                next_restart = None;
                restart_count = 0;
            }
            Ok(BackendCommand::Apply) => {
                let was_running =
                    desired_running || managed.tgws.is_some() || managed.botbridge.is_some();
                desired_running = was_running;
                do_stop = was_running;
                do_start = was_running;
                next_restart = None;
                restart_count = 0;
            }
            Ok(BackendCommand::Update { start_after }) => {
                managed.stop();
                desired_running = false;
                state.with(|s| {
                    s.running = false;
                    s.tgws_pid = None;
                    s.bot_pid = None;
                    s.tgws_ready = false;
                    s.bot_ready = false;
                    s.last_action = crate::i18n::tr("Обновление...", "Updating...").into();
                });
                let mut cfg = config.read().map(|c| c.clone()).unwrap_or_default();
                match apply_updates(&paths, &mut cfg, &update_status) {
                    Ok(UpdateOutcome::Components) => {
                        if let Ok(mut guard) = config.write() {
                            *guard = cfg;
                        }
                        state.with(|s| {
                            s.last_action = crate::i18n::tr("Обновлено", "Updated").into();
                            s.error = None;
                        });
                        if start_after {
                            desired_running = true;
                            do_start = true;
                            next_restart = None;
                            restart_count = 0;
                        }
                    }
                    Ok(UpdateOutcome::AppRestart) => {
                        if let Ok(mut guard) = config.write() {
                            *guard = cfg;
                        }
                        state.with(|s| {
                            s.last_action = crate::i18n::tr("Перезапуск для обновления", "Restarting for update").into();
                            s.error = None;
                        });
                        // Application will close itself after seeing restart_required;
                        // the external updater script copies files and starts it again.
                    }
                    Err(err) => {
                        crate::log_line(&format!("Update failed: {err}"));
                        if let Ok(mut st) = update_status.lock() {
                            st.busy = false;
                            st.error = Some(err.clone());
                            st.detail = crate::i18n::tr("Ошибка обновления", "Update failed").into();
                        }
                        state.with(|s| {
                            s.error = Some(err);
                            s.last_action = crate::i18n::tr("Ошибка обновления", "Update failed").into();
                        });
                        if start_after {
                            desired_running = true;
                            do_start = true;
                        }
                    }
                }
            }
            Ok(BackendCommand::Shutdown) => {
                managed.stop();
                state.with(|s| {
                    s.running = false;
                    s.tgws_pid = None;
                    s.bot_pid = None;
                    s.last_action = crate::i18n::tr("Остановлено", "Stopped").into();
                });
                return;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                managed.stop();
                return;
            }
        }

        if do_stop {
            managed.stop();
            state.with(|s| {
                s.running = false;
                s.tgws_pid = None;
                s.bot_pid = None;
                s.tgws_ready = false;
                s.bot_ready = false;
                s.last_action = crate::i18n::tr("Останавливаю...", "Stopping...").into();
            });
            crate::log_line("Services stopped");
        }

        if do_start {
            let cfg = config.read().map(|c| c.clone()).unwrap_or_default();
            match start_services(&paths, &cfg, &job, &mut managed, &state) {
                Ok(()) => {
                    desired_running = true;
                    next_restart = None;
                    last_restart = Instant::now();
                }
                Err(err) => {
                    crate::log_line(&format!("Start failed: {err}"));
                    state.with(|s| {
                        s.running = false;
                        s.error = Some(err);
                        s.last_action = crate::i18n::tr("Ошибка запуска", "Start failed").into();
                    });
                    desired_running = false;
                }
            }
        }

        if desired_running && managed.tgws.is_some() {
            let mut exited: Option<String> = None;
            if let Some(child) = managed.tgws.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => exited = Some(if crate::i18n::is_en() { format!("tg-ws-proxy exited: {status}") } else { format!("tg-ws-proxy завершился: {status}") }),
                    Ok(None) => {}
                    Err(err) => exited = Some(format!("tg-ws-proxy wait error: {err}")),
                }
            }
            if let Some(msg) = exited {
                crate::log_line(&msg);
                managed.stop_tgws();
                state.with(|s| {
                    s.tgws_pid = None;
                    s.tgws_ready = false;
                    s.error = Some(msg.clone());
                    s.last_action = crate::i18n::tr("tg-ws-proxy остановлен", "tg-ws-proxy stopped").into();
                });
                let auto = config
                    .read()
                    .map(|c| c.general.auto_restart)
                    .unwrap_or(true);
                if auto {
                    next_restart = Some(Instant::now() + Duration::from_secs(3));
                } else {
                    desired_running = false;
                }
            }
        }

        if desired_running && managed.botbridge.is_some() {
            let mut exited: Option<String> = None;
            if let Some(child) = managed.botbridge.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => exited = Some(if crate::i18n::is_en() { format!("Bot API bridge exited: {status}") } else { format!("Bot API bridge завершился: {status}") }),
                    Ok(None) => {}
                    Err(err) => exited = Some(format!("Bot API bridge wait error: {err}")),
                }
            }
            if let Some(msg) = exited {
                crate::log_line(&msg);
                managed.stop_botbridge();
                state.with(|s| {
                    s.bot_pid = None;
                    s.bot_ready = false;
                    s.last_action = crate::i18n::tr("Bot API bridge остановлен", "Bot API bridge stopped").into();
                });
                let auto = config
                    .read()
                    .map(|c| c.general.auto_restart)
                    .unwrap_or(true);
                if auto {
                    next_restart = Some(Instant::now() + Duration::from_secs(3));
                }
            }
        }

        if let Some(at) = next_restart {
            if Instant::now() >= at {
                next_restart = None;
                if restart_count < 10 || last_restart.elapsed() > Duration::from_secs(120) {
                    restart_count += 1;
                    last_restart = Instant::now();
                    crate::log_line("Auto-restarting services");
                    let cfg = config.read().map(|c| c.clone()).unwrap_or_default();
                    managed.stop();
                    match start_services(&paths, &cfg, &job, &mut managed, &state) {
                        Ok(()) => {
                            state.with(|s| s.restart_count += 1);
                        }
                        Err(err) => {
                            crate::log_line(&format!("Auto-restart failed: {err}"));
                            state.with(|s| {
                                s.error = Some(err);
                                s.running = false;
                            });
                            desired_running = false;
                        }
                    }
                } else {
                    crate::log_line("Auto-restart suppressed (too many failures)");
                    desired_running = false;
                    state.with(|s| {
                        s.running = false;
                        s.last_action = crate::i18n::tr("Слишком много сбоев", "Too many failures").into();
                    });
                }
            }
        }

        update_readiness(&config, &state, &managed);
    }
}

fn start_services(
    paths: &Paths,
    cfg: &AppConfig,
    job: &Job,
    managed: &mut Managed,
    state: &Arc<SharedState>,
) -> Result<(), String> {
    paths.ensure().map_err(|e| format!("create dirs: {e}"))?;
    if !paths.python_exe().exists() {
        return Err(format!(
            "{}: {}",
            crate::i18n::tr("Не найден встроенный Python", "Embedded Python not found"),
            paths.python_exe().display()
        ));
    }
    if !paths
        .tgws_app()
        .join("proxy")
        .join("tg_ws_proxy.py")
        .exists()
    {
        return Err(crate::i18n::tr(
            "Не найден tg-ws-proxy (components/tgws/app/proxy)",
            "tg-ws-proxy not found (components/tgws/app/proxy)",
        )
        .into());
    }
    if !is_hex_secret(&cfg.tgws.secret) {
        return Err(crate::i18n::tr(
            "Secret tg-ws-proxy должен быть 32 hex-символа",
            "tg-ws-proxy secret must contain 32 hex characters",
        )
        .into());
    }
    let dc_ips = parse_dc_ips(&cfg.tgws.dc_ips)?;

    managed.stop();
    let mut warnings = Vec::new();

    // tg-ws-proxy: MTProto egress to Telegram.
    let tgws_out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths.logs().join("tgws-console.log"))
        .map_err(|e| format!("open tgws console: {e}"))?;
    let tgws_err = tgws_out
        .try_clone()
        .map_err(|e| format!("clone tgws log: {e}"))?;

    let mut args: Vec<String> = vec![
        "-m".into(),
        "proxy.tg_ws_proxy".into(),
        "--host".into(),
        cfg.tgws.host.clone(),
        "--port".into(),
        cfg.tgws.port.to_string(),
        "--secret".into(),
        cfg.tgws.secret.clone(),
        "--log-file".into(),
        paths.tgws_log().to_string_lossy().to_string(),
        "--log-max-mb".into(),
        format!("{}", cfg.tgws.log_max_mb.max(1.0)),
        "--log-backups".into(),
        "1".into(),
        "--buf-kb".into(),
        cfg.tgws.buf_kb.to_string(),
        "--pool-size".into(),
        cfg.tgws.pool_size.to_string(),
    ];
    for dc in dc_ips {
        args.push("--dc-ip".into());
        args.push(dc);
    }
    for domain in parse_domain_list(&cfg.tgws.cfproxy_domains) {
        args.push("--cfproxy-domain".into());
        args.push(domain);
    }
    for domain in parse_domain_list(&cfg.tgws.cfproxy_worker_domains) {
        args.push("--cfproxy-worker-domain".into());
        args.push(domain);
    }
    if !cfg.tgws.cfproxy {
        args.push("--no-cfproxy".into());
    }
    if !cfg.tgws.h2 {
        args.push("--no-h2".into());
    }
    if cfg.tgws.no_secure {
        args.push("--no-secure".into());
    }
    if cfg.tgws.force_test_dc {
        args.push("--force-test-dc".into());
    }
    if !cfg.tgws.fake_tls_domain.trim().is_empty() {
        args.push("--fake-tls-domain".into());
        args.push(cfg.tgws.fake_tls_domain.trim().into());
    }
    if cfg.tgws.verbose || cfg.general.verbose_log {
        args.push("-v".into());
    }
    let mut tgws_cmd = Command::new(paths.python_exe());
    tgws_cmd
        .args(&args)
        .current_dir(paths.tgws_app())
        .creation_flags(CREATE_NO_WINDOW)
        .env("PYTHONUNBUFFERED", "1")
        .stdout(Stdio::from(tgws_out))
        .stderr(Stdio::from(tgws_err));
    let tgws = tgws_cmd
        .spawn()
        .map_err(|e| format!("spawn tg-ws-proxy: {e}"))?;
    job.assign(&tgws);
    managed.tgws = Some(tgws);
    crate::log_line("tg-ws-proxy started");

    // Local HTTP Bot API -> MTProto gateway.
    if cfg.botbridge.enabled {
        match spawn_botbridge(paths, cfg, job, managed) {
            Ok(pid) => crate::log_line(&format!("Bot API bridge started (PID {pid})")),
            Err(err) => {
                crate::log_line(&format!("Bot API bridge not started: {err}"));
                warnings.push(format!("Bot API bridge: {err}"));
            }
        }
    }

    let tgws_pid = managed.tgws.as_ref().map(|c| c.id());
    let bot_pid = managed.botbridge.as_ref().map(|c| c.id());
    state.with(|s| {
        s.running = true;
        s.error = None;
        s.tgws_pid = tgws_pid;
        s.bot_pid = bot_pid;
        s.started_at = Some(SystemTime::now());
        s.restart_count = 0;
        s.warnings = warnings;
        s.last_action = crate::i18n::tr("Запущено", "Running").into();
    });
    Ok(())
}

fn spawn_botbridge(
    paths: &Paths,
    cfg: &AppConfig,
    job: &Job,
    managed: &mut Managed,
) -> Result<u32, String> {
    if !paths.botbridge_app().join("main.py").exists() {
        return Err(format!(
            "{} ({})",
            crate::i18n::tr("не найден компонент botbridge", "botbridge component not found"),
            paths.botbridge_app().display()
        ));
    }
    let api_id = cfg.botbridge.api_id.trim();
    let api_hash = cfg.botbridge.api_hash.trim();
    if api_id.is_empty() || api_id.parse::<u64>().is_err() {
        return Err(crate::i18n::tr(
            "укажите числовой API ID (my.telegram.org)",
            "enter a numeric API ID (my.telegram.org)",
        )
        .into());
    }
    if api_hash.len() < 16 {
        return Err(crate::i18n::tr(
            "укажите API hash (my.telegram.org)",
            "enter API hash (my.telegram.org)",
        )
        .into());
    }
    let tokens = parse_tokens(&cfg.botbridge.tokens);
    if tokens.is_empty() {
        return Err(crate::i18n::tr(
            "укажите хотя бы один токен бота",
            "enter at least one bot token",
        )
        .into());
    }
    let tgws_host = if cfg.tgws.host == "0.0.0.0" || cfg.tgws.host.is_empty() {
        "127.0.0.1".to_string()
    } else {
        cfg.tgws.host.clone()
    };
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths.botbridge_log())
        .map_err(|e| format!("open botbridge log: {e}"))?;
    let err = log
        .try_clone()
        .map_err(|e| format!("clone botbridge log: {e}"))?;
    let data_dir = paths.data().join("botbridge");
    fs::create_dir_all(&data_dir).map_err(|e| format!("create botbridge data dir: {e}"))?;
    let launcher = format!(
        "import sys; sys.path.insert(0, r'{}'); from app.main import main; main()",
        paths.botbridge_dir().to_string_lossy()
    );
    let mut cmd = Command::new(paths.python_exe());
    cmd.arg("-c")
        .arg(launcher)
        .current_dir(paths.botbridge_dir())
        .env("TELEGRAM_API_ID", api_id)
        .env("TELEGRAM_API_HASH", api_hash)
        .env("ALLOWED_BOT_TOKENS", tokens.join(","))
        .env("MTPROXY_HOST", tgws_host)
        .env("MTPROXY_PORT", cfg.tgws.port.to_string())
        .env("MTPROXY_SECRET", cfg.tgws.secret.clone())
        .env("LISTEN_HOST", cfg.botbridge.host.clone())
        .env("LISTEN_PORT", cfg.botbridge.port.to_string())
        .env("DATA_DIR", data_dir.to_string_lossy().to_string())
        .env(
            "LOG_LEVEL",
            if cfg.tgws.verbose || cfg.general.verbose_log {
                "DEBUG"
            } else {
                "INFO"
            },
        )
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(err));
    let child = cmd
        .spawn()
        .map_err(|e| format!("spawn botbridge: {e}"))?;
    job.assign(&child);
    let pid = child.id();
    managed.botbridge = Some(child);
    Ok(pid)
}

fn update_readiness(
    config: &Arc<RwLock<AppConfig>>,
    state: &Arc<SharedState>,
    managed: &Managed,
) {
    let cfg = match config.read() {
        Ok(c) => c.clone(),
        Err(_) => return,
    };
    let tgws_ready = port_open(&cfg.tgws.host, cfg.tgws.port);
    let bot_ready = cfg.botbridge.enabled && port_open(&cfg.botbridge.host, cfg.botbridge.port);
    state.with(|s| {
        s.tgws_ready = tgws_ready && managed.tgws.is_some();
        s.bot_ready = bot_ready && managed.botbridge.is_some();
        if let Some(child) = managed.tgws.as_ref() {
            s.tgws_pid = Some(child.id());
        }
        if let Some(child) = managed.botbridge.as_ref() {
            s.bot_pid = Some(child.id());
        }
    });
}

fn port_open(host: &str, port: u16) -> bool {
    let host = if host == "0.0.0.0" { "127.0.0.1" } else { host };
    let addr = format!("{host}:{port}");
    match addr.to_socket_addrs_first() {
        Some(addr) => std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok(),
        None => false,
    }
}

trait ToSocketAddrExt {
    fn to_socket_addrs_first(&self) -> Option<std::net::SocketAddr>;
}

impl ToSocketAddrExt for String {
    fn to_socket_addrs_first(&self) -> Option<std::net::SocketAddr> {
        use std::net::ToSocketAddrs;
        self.as_str().to_socket_addrs().ok()?.next()
    }
}
