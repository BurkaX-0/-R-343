#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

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
    let Some(path) = ask_save_path(window, name).await? else {
        return Ok(false);
    };
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
async fn ask_save_path(window: tauri::WebviewWindow, name: String) -> Result<Option<PathBuf>, String> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_else(|| "txt".into());
    Ok(rfd::AsyncFileDialog::new()
        // Üst pencere verilmezse pencere uygulamanın arkasında açılabilir
        .set_parent(&window)
        .set_file_name(&name)
        .add_filter(ext.clone(), &[ext])
        .save_file()
        .await
        .map(|f| f.path().to_path_buf()))
}

/// Linux'ta GTK'nın kendi penceresi. Masaüstü portalı her kurulumda yoktur;
/// portal yokken rfd hata vermeden "vazgeçildi" döndürüyordu.
#[cfg(target_os = "linux")]
async fn ask_save_path(window: tauri::WebviewWindow, name: String) -> Result<Option<PathBuf>, String> {
    use gtk::prelude::*;
    use std::{cell::RefCell, rc::Rc};

    // Son kaydedilen klasör; ilk seferde Belgeler
    static LAST: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let w = window.clone();
    window
        .run_on_main_thread(move || {
            let dialog = gtk::FileChooserNative::new(
                Some("ΓR-343"),
                w.gtk_window().ok().as_ref(),
                gtk::FileChooserAction::Save,
                None,
                None,
            );
            dialog.set_modal(true);
            dialog.set_do_overwrite_confirmation(true);
            let last = LAST.lock().ok().and_then(|d| d.clone());
            if let Some(dir) = last.or_else(|| gtk::glib::user_special_dir(gtk::glib::UserDirectory::Documents)) {
                dialog.set_current_folder(dir);
            }
            dialog.set_current_name(&name);
            if let Some((_, ext)) = name.rsplit_once('.') {
                let filter = gtk::FileFilter::new();
                filter.set_name(Some(&format!("*.{ext}")));
                filter.add_pattern(&format!("*.{ext}"));
                dialog.add_filter(filter);
            }
            // Pencere, yanıt gelene kadar bellekte kalmalı
            let keep = Rc::new(RefCell::new(Some(dialog.clone())));
            dialog.connect_response(move |d, r| {
                let path = if r == gtk::ResponseType::Accept { d.filename() } else { None };
                if let (Some(dir), Ok(mut last)) = (path.as_ref().and_then(|p| p.parent()), LAST.lock()) {
                    *last = Some(dir.to_path_buf());
                }
                let _ = tx.try_send(path);
                d.destroy();
                keep.borrow_mut().take();
            });
            dialog.show();
        })
        .map_err(|e| e.to_string())?;
    rx.recv().await.ok_or_else(|| "save dialog closed".to_string())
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

/// WebKitGTK pencere kapanırken `pagehide` göndermez; son 0,7 saniyedeki
/// değişiklik "Son projeler"e yazılmadan kaybolurdu. Olay burada gönderilir,
/// yazmaya kısa süre tanınır, sonra pencere kapanır.
#[cfg(target_os = "linux")]
fn flush_then_close(window: &tauri::Window, event: &tauri::WindowEvent) {
    use tauri::Manager;
    let tauri::WindowEvent::CloseRequested { api, .. } = event else { return };
    let Some(w) = window.get_webview_window(window.label()) else { return };
    if w.eval("window.dispatchEvent(new Event('pagehide'))").is_err() {
        return;
    }
    api.prevent_close();
    let _ = w.hide();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let _ = w.destroy();
    });
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "linux")]
    let builder = builder.on_window_event(flush_then_close);
    builder
        .invoke_handler(tauri::generate_handler![call, save_text, print_page, set_theme, open_releases])
        .run(tauri::generate_context!())
        .expect("ΓR-343 failed to start");
}
