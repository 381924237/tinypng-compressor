use futures::stream::StreamExt;
use reqwest::header::{CONTENT_TYPE, LOCATION};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    sync::Arc,
};
use tauri::{AppHandle, Emitter, Manager};
use walkdir::WalkDir;

use crate::{
    models::{
        ApiKeyCheckResult, ApiKeyEntry, AppSettings, CompressRequest, CompressionDonePayload,
        CompressionMode, CompressionProgressPayload, CompressionResult, CompressionSummary,
        SelectionItem, SelectionKind,
    },
    utils::{
        build_output_path, extract_api_message, is_supported_image, parse_compression_count,
        TINIFY_SHRINK_ENDPOINT,
    },
};

pub fn read_settings(app: &AppHandle) -> Result<AppSettings, String> {
    let config_path = settings_path(app)?;

    if !config_path.exists() {
        return Ok(AppSettings::default());
    }

    let content =
        fs::read_to_string(&config_path).map_err(|error| format!("读取配置文件失败: {}", error))?;

    serde_json::from_str(&content).map_err(|error| format!("解析配置文件失败: {}", error))
}

pub fn write_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let config_path = settings_path(app)?;

    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("创建配置目录失败: {}", error))?;
    }

    let content = serde_json::to_string_pretty(settings)
        .map_err(|error| format!("序列化配置失败: {}", error))?;
    fs::write(config_path, content).map_err(|error| format!("写入配置失败: {}", error))
}

pub async fn check_api_key_status(api_key: String) -> Result<ApiKeyCheckResult, String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err("API Key 不能为空".into());
    }

    let client = reqwest::Client::new();
    let response = client
        .post(TINIFY_SHRINK_ENDPOINT)
        .basic_auth("api", Some(trimmed))
        .header(CONTENT_TYPE, "application/octet-stream")
        .body(Vec::<u8>::new())
        .send()
        .await
        .map_err(|error| format!("检测 API Key 失败: {}", error))?;

    let status_code = response.status();
    let compression_count = parse_compression_count(response.headers());
    let estimated_free_remaining = compression_count.map(|count| 500_u32.saturating_sub(count));
    let detail = response
        .text()
        .await
        .unwrap_or_else(|_| "未获取到响应详情".into());

    let (status, message) = if status_code.as_u16() == 401 {
        (
            "invalid".to_string(),
            extract_api_message(&detail, "API Key 无效或凭证错误"),
        )
    } else if status_code.is_client_error() || status_code.is_server_error() {
        (
            "valid".to_string(),
            extract_api_message(
                &detail,
                "API Key 认证通过，当前请求仅用于检测，不会执行真实压缩",
            ),
        )
    } else {
        (
            "valid".to_string(),
            "API Key 可用，当前请求已通过 TinyPNG 认证".to_string(),
        )
    };

    Ok(ApiKeyCheckResult {
        status,
        message,
        compression_count,
        estimated_free_remaining,
    })
}

const MAX_CONCURRENCY: usize = 5;

pub async fn compress_images(
    app: AppHandle,
    request: CompressRequest,
) -> Result<usize, String> {
    let settings = read_settings(&app)?;
    let api_key = resolve_api_key(&settings, request.api_key_id.as_deref())?;
    let files = expand_selection(&request.selection)?;

    if files.is_empty() {
        return Err("未找到可压缩的图片文件，请确认选择的是 PNG/JPEG/WebP/AVIF 图片".into());
    }

    let total = files.len();
    let mode = request.mode.clone();
    let api_key_name = api_key.name.clone();

    tauri::async_runtime::spawn(async move {
        let client = reqwest::Client::new();
        let completed = Arc::new(AtomicUsize::new(0));

        let results: Vec<CompressionResult> = futures::stream::iter(files)
            .map(|file_path| {
                let client = client.clone();
                let api_key = api_key.clone();
                let mode = mode.clone();
                let app = app.clone();
                let completed = completed.clone();

                async move {
                    let result = match compress_single_file(&client, &api_key, &file_path, &mode)
                        .await
                    {
                        Ok(r) => r,
                        Err(error_message) => {
                            let metadata_size =
                                fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
                            CompressionResult {
                                source_path: file_path.to_string_lossy().to_string(),
                                output_path: file_path.to_string_lossy().to_string(),
                                original_size: metadata_size,
                                compressed_size: 0,
                                compression_count: None,
                                mode,
                                status: "error".into(),
                                error_message: Some(error_message),
                            }
                        }
                    };

                    let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = app.emit(
                        "compression:progress",
                        CompressionProgressPayload {
                            result: result.clone(),
                            completed: done,
                            total,
                        },
                    );

                    result
                }
            })
            .buffer_unordered(MAX_CONCURRENCY)
            .collect()
            .await;

        let mut total_original_size = 0_u64;
        let mut total_compressed_size = 0_u64;
        let mut total_succeeded = 0_usize;

        for r in &results {
            if r.status == "success" {
                total_original_size += r.original_size;
                total_compressed_size += r.compressed_size;
                total_succeeded += 1;
            }
        }

        let summary = CompressionSummary {
            total_discovered: results.len(),
            total_failed: results.len().saturating_sub(total_succeeded),
            total_succeeded,
            total_original_size,
            total_compressed_size,
            used_api_key_name: api_key_name,
            used_mode: request.mode,
            results,
        };

        let _ = app.emit("compression:done", CompressionDonePayload { summary });
    });

    Ok(total)
}

async fn compress_single_file(
    client: &reqwest::Client,
    api_key: &ApiKeyEntry,
    source_path: &Path,
    mode: &CompressionMode,
) -> Result<CompressionResult, String> {
    let source_bytes = fs::read(source_path).map_err(|error| format!("读取文件失败: {}", error))?;
    let original_size = source_bytes.len() as u64;

    let shrink_response = client
        .post(TINIFY_SHRINK_ENDPOINT)
        .basic_auth("api", Some(&api_key.key))
        .header(CONTENT_TYPE, "application/octet-stream")
        .body(source_bytes)
        .send()
        .await
        .map_err(|error| format!("上传到 TinyPNG 失败: {}", error))?;

    if !shrink_response.status().is_success() {
        let detail = shrink_response
            .text()
            .await
            .unwrap_or_else(|_| "未知错误".into());
        return Err(format!("TinyPNG 返回失败: {}", detail));
    }

    let compression_count = parse_compression_count(shrink_response.headers());
    let output_location = shrink_response
        .headers()
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| "TinyPNG 响应缺少输出地址".to_string())?
        .to_string();

    let output_response = client
        .get(output_location)
        .basic_auth("api", Some(&api_key.key))
        .send()
        .await
        .map_err(|error| format!("下载压缩文件失败: {}", error))?;

    if !output_response.status().is_success() {
        let detail = output_response
            .text()
            .await
            .unwrap_or_else(|_| "未知错误".into());
        return Err(format!("获取压缩结果失败: {}", detail));
    }

    let output_bytes = output_response
        .bytes()
        .await
        .map_err(|error| format!("读取压缩结果失败: {}", error))?;
    let output_path = build_output_path(source_path, mode)?;

    fs::write(&output_path, &output_bytes).map_err(|error| format!("写入压缩结果失败: {}", error))?;

    Ok(CompressionResult {
        source_path: source_path.to_string_lossy().to_string(),
        output_path: output_path.to_string_lossy().to_string(),
        original_size,
        compressed_size: output_bytes.len() as u64,
        compression_count,
        mode: mode.clone(),
        status: "success".into(),
        error_message: None,
    })
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("获取应用配置目录失败: {}", error))?;

    Ok(app_dir.join("tinypng-settings.json"))
}

fn resolve_api_key(settings: &AppSettings, api_key_id: Option<&str>) -> Result<ApiKeyEntry, String> {
    let target_id = api_key_id
        .or(settings.active_api_key_id.as_deref())
        .ok_or_else(|| "请先选择一个可用的 API Key".to_string())?;

    settings
        .api_keys
        .iter()
        .find(|entry| entry.id == target_id)
        .cloned()
        .filter(|entry| !entry.key.trim().is_empty())
        .ok_or_else(|| "当前 API Key 不存在或内容为空".to_string())
}

pub fn scan_folder_images(folder: &str) -> Result<Vec<String>, String> {
    let base_path = PathBuf::from(folder);
    if !base_path.is_dir() {
        return Err(format!("路径不是有效的文件夹: {}", folder));
    }

    let mut files = Vec::new();
    for entry in WalkDir::new(&base_path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.into_path();
        if is_supported_image(&path) {
            files.push(path.to_string_lossy().to_string());
        }
    }

    Ok(files)
}

fn expand_selection(selection: &[SelectionItem]) -> Result<Vec<PathBuf>, String> {
    let mut discovered = Vec::new();
    let mut seen = HashSet::new();

    for item in selection {
        let base_path = PathBuf::from(&item.path);
        match item.kind {
            SelectionKind::File => {
                if base_path.is_file() && is_supported_image(&base_path) {
                    let key = base_path.to_string_lossy().to_string();
                    if seen.insert(key) {
                        discovered.push(base_path);
                    }
                }
            }
            SelectionKind::Folder => {
                if !base_path.is_dir() {
                    continue;
                }

                for entry in WalkDir::new(&base_path)
                    .into_iter()
                    .filter_map(Result::ok)
                    .filter(|entry| entry.file_type().is_file())
                {
                    let path = entry.into_path();
                    if !is_supported_image(&path) {
                        continue;
                    }

                    let key = path.to_string_lossy().to_string();
                    if seen.insert(key) {
                        discovered.push(path);
                    }
                }
            }
        }
    }

    Ok(discovered)
}
