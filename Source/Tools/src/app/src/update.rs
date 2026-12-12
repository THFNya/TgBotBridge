use crate::config::{AppConfig, Paths};
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const UA: &str = "TgBotBridge/1.0";
const TGWS_REPO: &str = "Flowseal/tg-ws-proxy";

#[derive(Clone, Debug, Default)]
pub struct AvailableUpdates {
    pub tgws_latest: String,
    pub tgws_current: String,
    pub checked_at: u64,
    pub error: Option<String>,
}

impl AvailableUpdates {
    pub fn has_tgws(&self) -> bool {
        version_gt(&self.tgws_latest, &self.tgws_current)
    }
    pub fn any(&self) -> bool {
        self.has_tgws()
    }
}

#[derive(Clone, Debug, Default)]
pub struct UpdateStatus {
    pub busy: bool,
    pub title: String,
    pub detail: String,
    pub error: Option<String>,
    pub finished: bool,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
}

fn agent() -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(120))
        .timeout_write(Duration::from_secs(30))
        .user_agent(UA);
    if let Ok(connector) = ureq::native_tls::TlsConnector::new() {
        builder = builder.tls_connector(Arc::new(connector));
    }
    builder.build()
}

fn gh_release(repo: &str) -> Result<GhRelease, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = agent()
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub API {repo}: {e}"))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("GitHub API body: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("GitHub API JSON: {e}"))
}

pub fn check_updates(paths: &Paths, cfg: &AppConfig) -> AvailableUpdates {
    let mut out = AvailableUpdates {
        tgws_current: cfg.components.tgws_version.clone(),
        checked_at: now_secs(),
        ..Default::default()
    };
    match gh_release(TGWS_REPO) {
        Ok(rel) => out.tgws_latest = normalize_version(&rel.tag_name),
        Err(err) => out.error = Some(err),
    }
    if paths.tgws_app().join("proxy").join("__init__.py").exists() {
        out.tgws_current =
            installed_version(paths).unwrap_or_else(|| out.tgws_current.clone());
    }
    out
}

fn installed_version(paths: &Paths) -> Option<String> {
    fs::read_to_string(paths.tgws_app().join("VERSION"))
        .ok()
        .map(|s| normalize_version(s.trim()))
        .filter(|s| !s.is_empty())
}

pub fn apply_updates(
    paths: &Paths,
    cfg: &mut AppConfig,
    status: &Arc<Mutex<UpdateStatus>>,
) -> Result<(), String> {
    if let Ok(mut st) = status.lock() {
        st.busy = true;
        st.finished = false;
        st.error = None;
        st.title = "Обновление tg-ws-proxy".into();
        st.detail = "Получение информации о релизе...".into();
    }

    let release = gh_release(TGWS_REPO)?;
    let version = normalize_version(&release.tag_name);
    set_status(
        status,
        "Загрузка tg-ws-proxy",
        &format!("Версия v{version}"),
    );
    update_tgws(paths, &version, status)?;

    cfg.components.tgws_version = version;
    cfg.components.last_update_check = now_secs();
    cfg.save(paths).map_err(|e| format!("save config: {e}"))?;

    if let Ok(mut st) = status.lock() {
        st.busy = false;
        st.finished = true;
        st.detail = "Компонент обновлён".into();
    }
    crate::log_line("tg-ws-proxy updated");
    Ok(())
}

fn set_status(status: &Arc<Mutex<UpdateStatus>>, title: &str, detail: &str) {
    if let Ok(mut st) = status.lock() {
        st.title = title.into();
        st.detail = detail.into();
    }
    crate::log_line(&format!("{title}: {detail}"));
}

fn update_tgws(
    paths: &Paths,
    version: &str,
    status: &Arc<Mutex<UpdateStatus>>,
) -> Result<(), String> {
    let url =
        format!("https://github.com/{TGWS_REPO}/archive/refs/tags/v{version}.zip");
    let temp_dir = paths.runtime_root().join("update-tmp");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;
    let zip_path = temp_dir.join("tgws-src.zip");
    set_status(status, "Загрузка tg-ws-proxy", &format!("v{version}"));
    download(&url, &zip_path)?;

    set_status(
        status,
        "Распаковка tg-ws-proxy",
        "Обновление proxy и utils",
    );
    let mut archive = zip::ZipArchive::new(File::open(&zip_path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("zip: {e}"))?;
    let staging = temp_dir.join("src");
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if !name.contains("/proxy/") && !name.contains("/utils/") {
            continue;
        }
        let rel = if let Some(pos) = name.find("/proxy/") {
            &name[pos + 1..]
        } else if let Some(pos) = name.find("/utils/") {
            &name[pos + 1..]
        } else {
            continue;
        };
        if rel.contains("..") || rel.ends_with('/') {
            continue;
        }
        let out = staging.join(rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        fs::write(out, buf).map_err(|e| e.to_string())?;
    }
    if !staging.join("proxy").join("tg_ws_proxy.py").exists() {
        return Err("В архиве tg-ws-proxy не найден proxy/tg_ws_proxy.py".into());
    }

    let app_dir = paths.tgws_app();
    fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
    for folder in ["proxy", "utils"] {
        let src = staging.join(folder);
        let dst = app_dir.join(folder);
        if src.exists() {
            let _ = fs::remove_dir_all(&dst);
            copy_dir(&src, &dst)?;
        }
    }
    fs::write(app_dir.join("VERSION"), format!("{version}\n")).map_err(|e| e.to_string())?;
    fs::write(
        app_dir.join("SOURCE_URL"),
        format!("https://github.com/{TGWS_REPO}/tree/v{version}\n"),
    )
    .map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(&temp_dir);
    Ok(())
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    let resp = agent()
        .get(url)
        .call()
        .map_err(|e| format!("download {url}: {e}"))?;
    let mut reader = resp.into_reader();
    let mut file = File::create(dest).map_err(|e| format!("create {}: {e}", dest.display()))?;
    std::io::copy(&mut reader, &mut file).map_err(|e| format!("write {}: {e}", dest.display()))?;
    file.flush().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn normalize_version(v: &str) -> String {
    v.trim().trim_start_matches('v').trim().to_string()
}

pub fn version_gt(a: &str, b: &str) -> bool {
    let a = normalize_version(a);
    let b = normalize_version(b);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let pa = parse_version(&a);
    let pb = parse_version(&b);
    for i in 0..pa.len().max(pb.len()) {
        let x = *pa.get(i).unwrap_or(&0);
        let y = *pb.get(i).unwrap_or(&0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn parse_version(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
