#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gr_core::atmosphere::isa_with_offset;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Atmosphere {
    temperature: f64,
    pressure: f64,
    density: f64,
    speed_of_sound: f64,
    dynamic_viscosity: f64,
    kinematic_viscosity: f64,
}

/// Geometrik irtifa [m] ve ISA sapması [K] için atmosfer durumu.
#[tauri::command]
fn atmosphere(altitude_m: f64, delta_t: f64) -> Result<Atmosphere, String> {
    let s = isa_with_offset(altitude_m, delta_t)
        .map_err(|_| format!("İrtifa model sınırları dışında: {altitude_m} m"))?;
    Ok(Atmosphere {
        temperature: s.temperature,
        pressure: s.pressure,
        density: s.density,
        speed_of_sound: s.speed_of_sound,
        dynamic_viscosity: s.dynamic_viscosity,
        kinematic_viscosity: s.kinematic_viscosity,
    })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![atmosphere])
        .run(tauri::generate_context!())
        .expect("ΓR-343 başlatılamadı");
}
