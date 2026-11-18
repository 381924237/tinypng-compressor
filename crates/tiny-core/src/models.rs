use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyEntry {
    pub id: String,
    pub name: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub api_keys: Vec<ApiKeyEntry>,
    pub active_api_key_id: Option<String>,
    pub default_mode: CompressionMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            api_keys: Vec::new(),
            active_api_key_id: None,
            default_mode: CompressionMode::Replace,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CompressionMode {
    Replace,
    Copy,
}

impl std::str::FromStr for CompressionMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "replace" => Ok(CompressionMode::Replace),
            "copy" => Ok(CompressionMode::Copy),
            other => Err(format!("无效的压缩模式: {}（可选 replace / copy）", other)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SelectionKind {
    File,
    Folder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionItem {
    pub path: String,
    pub kind: SelectionKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressRequest {
    pub selection: Vec<SelectionItem>,
    pub mode: CompressionMode,
    pub api_key_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionResult {
    pub source_path: String,
    pub output_path: String,
    pub original_size: u64,
    pub compressed_size: u64,
    pub compression_count: Option<u32>,
    pub mode: CompressionMode,
    pub status: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionSummary {
    pub results: Vec<CompressionResult>,
    pub total_discovered: usize,
    pub total_succeeded: usize,
    pub total_failed: usize,
    pub total_original_size: u64,
    pub total_compressed_size: u64,
    pub used_api_key_name: String,
    pub used_mode: CompressionMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyCheckResult {
    pub status: String,
    pub message: String,
    pub compression_count: Option<u32>,
    pub estimated_free_remaining: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionProgressPayload {
    pub result: CompressionResult,
    pub completed: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionDonePayload {
    pub summary: CompressionSummary,
}
