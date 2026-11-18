use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::models::AppSettings;

/// Tauri 应用标识符，用于定位与桌面端共享的配置目录。
pub const APP_IDENTIFIER: &str = "com.xxxu.tauriapp";
pub const SETTINGS_FILE: &str = "tinypng-settings.json";

/// 解析配置目录，优先级：
/// 1. `TINYPNG_CONFIG_DIR` 环境变量
/// 2. 系统配置目录 + 应用标识符（与桌面端一致）
pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("TINYPNG_CONFIG_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    platform_config_dir().join(APP_IDENTIFIER)
}

pub fn settings_file(dir: &Path) -> PathBuf {
    dir.join(SETTINGS_FILE)
}

pub fn read_settings_from(dir: &Path) -> Result<AppSettings, String> {
    let config_path = settings_file(dir);
    if !config_path.exists() {
        return Ok(AppSettings::default());
    }

    let content =
        fs::read_to_string(&config_path).map_err(|error| format!("读取配置文件失败: {}", error))?;

    serde_json::from_str(&content).map_err(|error| format!("解析配置文件失败: {}", error))
}

pub fn write_settings_to(dir: &Path, settings: &AppSettings) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("创建配置目录失败: {}", error))?;
    let config_path = settings_file(dir);
    let content = serde_json::to_string_pretty(settings)
        .map_err(|error| format!("序列化配置失败: {}", error))?;
    fs::write(config_path, content).map_err(|error| format!("写入配置失败: {}", error))
}

fn platform_config_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home_dir().join("Library").join("Application Support")
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join("AppData").join("Roaming"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| home_dir().join(".config"))
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
