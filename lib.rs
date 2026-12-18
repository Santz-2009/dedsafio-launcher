mod auth;
mod launcher;
mod server_ping;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            auth::create_offline_account,
            auth::login_microsoft_webview,
            server_ping::get_server_status,
            launcher::install_and_launch,
            launcher::open_game_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
