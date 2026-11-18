use tauri::AppHandle;
use tiny_core::compress::scan_folder_images;

use crate::{
    models::{ApiKeyCheckResult, AppSettings, CompressRequest},
    services,
    utils::SUPPORTED_EXTENSIONS,
};
use rfd::FileDialog;

#[tauri::command]
pub fn load_settings(app: AppHandle) -> Result<AppSettings, String> {
    services::read_settings(&app)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    services::write_settings(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn pick_image_files() -> Option<Vec<String>> {
    FileDialog::new()
        .add_filter("Image", &SUPPORTED_EXTENSIONS)
        .set_title("选择要压缩的图片")
        .pick_files()
        .map(|paths| {
            paths
                .into_iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect()
        })
}

#[tauri::command]
pub fn pick_image_folder() -> Option<String> {
    FileDialog::new()
        .set_title("选择包含图片的文件夹")
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn scan_folder(folder: String) -> Result<Vec<String>, String> {
    scan_folder_images(&folder)
}

#[tauri::command]
pub async fn check_api_key_status(api_key: String) -> Result<ApiKeyCheckResult, String> {
    services::check_api_key_status(api_key).await
}

#[tauri::command]
pub async fn compress_images(
    app: AppHandle,
    request: CompressRequest,
) -> Result<usize, String> {
    services::compress_images(app, request).await
}
