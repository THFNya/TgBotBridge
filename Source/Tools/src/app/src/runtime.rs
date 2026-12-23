use crate::config::Paths;
use std::fs::{self, File};
use std::io;
use std::time::UNIX_EPOCH;

/// Extract components.zip to %LOCALAPPDATA%\TgBotBridge\runtime on first run or
/// after the application bundle changes. Keeping the Python runtime outside the
/// portable App folder keeps the distribution tiny in terms of file count while
/// avoiding per-launch extraction (unlike onefile packers).
pub fn ensure_runtime(paths: &Paths) -> Result<(), String> {
    let zip_path = paths.components_zip();
    if !zip_path.exists() {
        let path = zip_path.display();
        return Err(if crate::i18n::is_en() {
            format!(
                "{path} not found.\n\nIncomplete build: rebuild the application \
                 (Tools/scripts/build.ps1)."
            )
        } else {
            format!(
                "Не найден {path}.\n\nСборка неполная: пересоберите приложение \
                 (Tools/scripts/build.ps1)."
            )
        });
    }
    let meta = fs::metadata(&zip_path).map_err(|e| e.to_string())?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let marker = format!(
        "{}\n{}\n{}\n",
        env!("CARGO_PKG_VERSION"),
        meta.len(),
        modified
    );
    let runtime = paths.runtime_root();
    let marker_path = runtime.join("bundle.version");
    let components = paths.components();
    let key_files = [
        components.join("tgws").join("python").join("python.exe"),
        components
            .join("tgws")
            .join("app")
            .join("proxy")
            .join("tg_ws_proxy.py"),
        components.join("botbridge").join("app").join("main.py"),
    ];
    let extracted = marker_path
        .exists()
        && fs::read_to_string(&marker_path)
            .map(|s| s == marker)
            .unwrap_or(false)
        && key_files.iter().all(|p| p.exists());
    if extracted {
        return Ok(());
    }

    crate::log_line(&format!(
        "Extracting runtime bundle to {}",
        runtime.display()
    ));
    if runtime.exists() {
        fs::remove_dir_all(&runtime)
            .map_err(|e| format!("clear runtime dir {}: {e}", runtime.display()))?;
    }
    fs::create_dir_all(&runtime)
        .map_err(|e| format!("create runtime dir {}: {e}", runtime.display()))?;

    let file = File::open(&zip_path).map_err(|e| format!("open bundle: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("open zip: {e}"))?;
    let mut files = 0u32;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("zip entry {i}: {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let out = runtime.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out)
                .map_err(|e| format!("mkdir {}: {e}", out.display()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        let mut dst = File::create(&out)
            .map_err(|e| format!("create {}: {e}", out.display()))?;
        io::copy(&mut entry, &mut dst)
            .map_err(|e| format!("extract {}: {e}", out.display()))?;
        files += 1;
    }
    if !key_files.iter().all(|p| p.exists()) {
        let _ = fs::remove_dir_all(&runtime);
        return Err(crate::i18n::tr(
            "В components.zip отсутствуют обязательные файлы компонентов.",
            "components.zip is missing required component files.",
        )
        .into());
    }
    fs::write(&marker_path, marker)
        .map_err(|e| format!("write runtime marker: {e}"))?;
    crate::log_line(&format!(
        "Runtime ready: {} files in {}",
        files,
        runtime.display()
    ));
    Ok(())
}
