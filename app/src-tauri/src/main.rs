#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Tek giriş noktası: tüm hesap komutları gr-api üzerinden.
/// Ağır hesaplar (viskoz polar) arayüzü dondurmasın diye ayrı iş parçacığında.
#[tauri::command]
async fn call(cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || gr_api::dispatch(&cmd, args))
        .await
        .map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("ΓR-343 failed to start");
}
