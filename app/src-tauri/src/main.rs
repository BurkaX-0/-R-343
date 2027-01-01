#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Tek giriş noktası: tüm hesap komutları gr-api üzerinden.
/// Ağır hesaplar (viskoz polar) arayüzü dondurmasın diye ayrı iş parçacığında.
#[tauri::command]
async fn call(cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || gr_api::dispatch(&cmd, args))
        .await
        .map_err(|e| e.to_string())?
}

/// Yerel "farklı kaydet" penceresi; kullanıcı vazgeçerse false.
/// Yol her zaman kullanıcının pencerede seçtiği yoldur, arayüzden gelmez.
#[tauri::command]
async fn save_text(window: tauri::WebviewWindow, name: String, text: String) -> Result<bool, String> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_else(|| "txt".into());
    let Some(file) = rfd::AsyncFileDialog::new()
        // Üst pencere verilmezse pencere uygulamanın arkasında açılabilir
        .set_parent(&window)
        .set_file_name(&name)
        .add_filter(ext.clone(), &[ext])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    std::fs::write(file.path(), text).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Yazdırma penceresi ("PDF olarak kaydet" buradan seçilir)
#[tauri::command]
fn print_page(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|e| e.to_string())
}

/// Pencere başlığının tonu; "system" ve tanınmayan değerler sisteme uyar
#[tauri::command]
fn set_theme(window: tauri::WebviewWindow, theme: String) -> Result<(), String> {
    let t = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(t).map_err(|e| e.to_string())
}

/// Sürüm sayfasını varsayılan tarayıcıda açar. Adres sabittir; arayüzden
/// adres alınmaz ve uygulama kendiliğinden ağa bağlanmaz.
#[tauri::command]
fn open_releases() -> Result<(), String> {
    const URL: &str = "https://github.com/BurkaX-0/GR-343/releases";
    #[cfg(target_os = "windows")]
    let mut c = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut c = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = std::process::Command::new("xdg-open");
    c.arg(URL).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![call, save_text, print_page, set_theme, open_releases])
        .run(tauri::generate_context!())
        .expect("ΓR-343 failed to start");
}
