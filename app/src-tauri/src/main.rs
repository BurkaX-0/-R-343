#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Tek giriş noktası: tüm hesap komutları gr-api üzerinden.
#[tauri::command]
fn call(cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    gr_api::dispatch(&cmd, args)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("ΓR-343 failed to start");
}
