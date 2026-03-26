use std::path::{Path, PathBuf};

use crate::models::CompressionMode;

pub const TINIFY_SHRINK_ENDPOINT: &str = "https://api.tinify.com/shrink";
pub const COPY_SUFFIX: &str = "-tinified";
pub const SUPPORTED_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "avif"];

pub fn parse_compression_count(headers: &reqwest::header::HeaderMap) -> Option<u32> {
    headers
        .get("Compression-Count")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u32>().ok())
}

pub fn extract_api_message(detail: &str, fallback: &str) -> String {
    serde_json::from_str::<serde_json::Value>(detail)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(|message| message.as_str())
                .map(ToString::to_string)
        })
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .map(|extension| SUPPORTED_EXTENSIONS.contains(&extension.as_str()))
        .unwrap_or(false)
}

pub fn build_output_path(source_path: &Path, mode: &CompressionMode) -> Result<PathBuf, String> {
    if *mode == CompressionMode::Replace {
        return Ok(source_path.to_path_buf());
    }

    let stem = source_path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "无法解析文件名".to_string())?;
    let extension = source_path
        .extension()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "无法解析文件扩展名".to_string())?;
    let parent = source_path
        .parent()
        .ok_or_else(|| "无法解析输出目录".to_string())?;

    let mut index = 0_u32;
    loop {
        let suffix = if index == 0 {
            COPY_SUFFIX.to_string()
        } else {
            format!("{}-{}", COPY_SUFFIX, index)
        };
        let candidate = parent.join(format!("{}{}.{}", stem, suffix, extension));
        if !candidate.exists() {
            return Ok(candidate);
        }
        index += 1;
    }
}
