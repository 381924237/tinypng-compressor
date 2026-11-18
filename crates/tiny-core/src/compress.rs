use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use futures::stream::StreamExt;
use reqwest::header::{CONTENT_TYPE, LOCATION};
use walkdir::WalkDir;

use crate::{
    models::{
        ApiKeyCheckResult, ApiKeyEntry, AppSettings, CompressionMode, CompressionResult,
        CompressionSummary, SelectionItem, SelectionKind,
    },
    utils::{
        build_output_path, extract_api_message, is_supported_image, parse_compression_count,
        TINIFY_SHRINK_ENDPOINT,
    },
};

pub const MAX_CONCURRENCY: usize = 5;

/// 每张图片压缩完成后触发的回调，用于上报进度。
pub type ProgressFn = Arc<dyn Fn(&CompressionResult) + Send + Sync>;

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

/// 从配置中解析出要使用的 API Key。
pub fn resolve_api_key(
    settings: &AppSettings,
    api_key_id: Option<&str>,
) -> Result<ApiKeyEntry, String> {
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

pub fn expand_selection(selection: &[SelectionItem]) -> Result<Vec<PathBuf>, String> {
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

/// 并发压缩一组文件，返回每条结果（顺序不保证）。
pub async fn compress_batch(
    api_key: ApiKeyEntry,
    files: Vec<PathBuf>,
    mode: CompressionMode,
    on_result: Option<ProgressFn>,
) -> Vec<CompressionResult> {
    let client = reqwest::Client::new();

    futures::stream::iter(files)
        .map(|file_path| {
            let client = client.clone();
            let api_key = api_key.clone();
            let mode = mode.clone();
            let on_result = on_result.clone();

            async move {
                let result = match compress_single_file(&client, &api_key, &file_path, &mode).await
                {
                    Ok(result) => result,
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

                if let Some(callback) = on_result.as_ref() {
                    callback(&result);
                }

                result
            }
        })
        .buffer_unordered(MAX_CONCURRENCY)
        .collect()
        .await
}

pub async fn compress_single_file(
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

pub fn summarize(
    results: Vec<CompressionResult>,
    api_key_name: String,
    mode: CompressionMode,
) -> CompressionSummary {
    let mut total_original_size = 0_u64;
    let mut total_compressed_size = 0_u64;
    let mut total_succeeded = 0_usize;

    for result in &results {
        if result.status == "success" {
            total_original_size += result.original_size;
            total_compressed_size += result.compressed_size;
            total_succeeded += 1;
        }
    }

    CompressionSummary {
        total_discovered: results.len(),
        total_failed: results.len().saturating_sub(total_succeeded),
        total_succeeded,
        total_original_size,
        total_compressed_size,
        used_api_key_name: api_key_name,
        used_mode: mode,
        results,
    }
}
