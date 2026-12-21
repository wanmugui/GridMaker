use super::*;
use std::{env, process::Command};

pub fn slot(d: &V) -> Result<PathBuf, String> {
    let home = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        home("LOCALAPPDATA").or_else(|| home("APPDATA"))
    } else if cfg!(target_os = "macos") {
        home("HOME").map(|p| p.join("Library/Application Support"))
    } else {
        home("XDG_DATA_HOME").or_else(|| home("HOME").map(|p| p.join(".local/share")))
    }
    .ok_or("找不到用户数据目录")?;
    // Stable FNV-1a namespace; restore independently verifies the full project.
    let id = serde_json::to_vec(d)
        .map_err(|e| e.to_string())?
        .iter()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
    Ok(base
        .join("GridMaker")
        .join(format!("{id:016x}"))
        .join("GridMaker.quick.json"))
}

pub fn pack(d: &V) -> Result<String, String> {
    let script = match env::var_os("GRIDMAKER_PACKER") {
        Some(p) => PathBuf::from(p),
        None => env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("pack.py"),
    };
    if !script.is_file() {
        return Err("找不到 pack.py，请设置 GRIDMAKER_PACKER".into());
    }
    let dir = env::temp_dir().join(format!(
        "gridmaker-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let level = dir.join("level.json");
    let result = save_file(d, &level).and_then(|_| {
        Command::new(if cfg!(windows) { "python" } else { "python3" })
            .env("PYTHONUTF8", "1")
            .arg(script)
            .arg(&level)
            .arg("--runtime")
            .arg(env::current_exe().map_err(|e| e.to_string())?)
            .arg("--editor")
            .output()
            .map_err(|e| e.to_string())
    });
    let _ = fs::remove_file(level);
    let _ = fs::remove_dir(dir);
    let out = result?;
    if !out.status.success() {
        return Err(format!(
            "{} {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(format!(
        "打包程序已结束 {}",
        String::from_utf8_lossy(&out.stdout).trim()
    ))
}
