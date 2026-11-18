use std::{path::PathBuf, sync::Arc};

use tauri::{AppHandle, Emitter, Manager};
use tiny_core::{
    compress as core,
    models::{
        ApiKeyCheckResult, AppSettings, CompressRequest, CompressionDonePayload,
        CompressionProgressPayload,
    },
    settings as core_settings,
};

pub fn read_settings(app: &AppHandle) -> Result<AppSettings, String> {
    core_settings::read_settings_from(&settings_dir(app)?)
}

pub fn write_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    core_settings::write_settings_to(&settings_dir(app)?, settings)
}

pub async fn check_api_key_status(api_key: String) -> Result<ApiKeyCheckResult, String> {
    core::check_api_key_status(api_key).await
}

pub async fn compress_images(app: AppHandle, request: CompressRequest) -> Result<usize, String> {
    let settings = read_settings(&app)?;
    let api_key = core::resolve_api_key(&settings, request.api_key_id.as_deref())?;
    let files = core::expand_selection(&request.selection)?;

    if files.is_empty() {
        return Err("未找到可压缩的图片文件，请确认选择的是 PNG/JPEG/WebP/AVIF 图片".into());
    }

    let total = files.len();
    let mode = request.mode.clone();
    let api_key_name = api_key.name.clone();

    tauri::async_runtime::spawn(async move {
        let app_for_progress = app.clone();
        let completed = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        let on_result: core::ProgressFn = {
            let completed = completed.clone();
            Arc::new(move |result: &tiny_core::models::CompressionResult| {
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let _ = app_for_progress.emit(
                    "compression:progress",
                    CompressionProgressPayload {
                        result: result.clone(),
                        completed: done,
                        total,
                    },
                );
            })
        };

        let results = core::compress_batch(api_key, files, mode.clone(), Some(on_result)).await;
        let summary = core::summarize(results, api_key_name, mode);

        let _ = app.emit("compression:done", CompressionDonePayload { summary });
    });

    Ok(total)
}

fn settings_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|error| format!("获取应用配置目录失败: {}", error))
}
