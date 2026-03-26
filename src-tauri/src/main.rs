mod commands;
mod models;
mod services;
mod utils;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::load_settings,
            commands::save_settings,
            commands::pick_image_files,
            commands::pick_image_folder,
            commands::scan_folder,
            commands::check_api_key_status,
            commands::compress_images
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
