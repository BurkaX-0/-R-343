//! Arayüz komutları. Her komut JSON girdi alır, JSON çıktı verir.
//! Tauri (`call`) ve geliştirme sunucusu (`/api/<komut>`) aynı `dispatch`'i kullanır.

use gr_core::airfoil::{
    io::{parse_dat, to_selig},
    naca::{naca_with, ThicknessMode},
    panel::PanelSolver,
    Airfoil,
};
use gr_core::atmosphere::isa_with_offset;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AirfoilDto {
    pub name: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub max_thickness: f64,
    pub max_thickness_x: f64,
    pub max_camber: f64,
    pub max_camber_x: f64,
    pub te_gap: f64,
}

impl From<&Airfoil> for AirfoilDto {
    fn from(a: &Airfoil) -> Self {
        let p = a.section_props();
        AirfoilDto {
            name: a.name.clone(),
            x: a.x.clone(),
            y: a.y.clone(),
            max_thickness: p.max_thickness,
            max_thickness_x: p.max_thickness_x,
            max_camber: p.max_camber,
            max_camber_x: p.max_camber_x,
            te_gap: p.te_gap,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NacaArgs {
    designation: String,
    #[serde(default)]
    vertical_thickness: bool,
    #[serde(default)]
    closed_te: bool,
    #[serde(default = "default_panels")]
    panels: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DatArgs {
    text: String,
    /// 0: dosyadaki noktaları olduğu gibi kullan
    #[serde(default)]
    panels: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InviscidArgs {
    x: Vec<f64>,
    y: Vec<f64>,
    alphas: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtmoArgs {
    altitude_m: f64,
    #[serde(default)]
    delta_t: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportArgs {
    name: String,
    x: Vec<f64>,
    y: Vec<f64>,
}

fn default_panels() -> usize {
    160
}

/// En fazla panel sayısı: yoğun LU çözümü O(n³), 1000 düğüm ~0.3 s.
const MAX_PANELS: usize = 1000;

fn args<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("invalid arguments: {e}"))
}

pub fn dispatch(cmd: &str, input: Value) -> Result<Value, String> {
    match cmd {
        "naca" => {
            let a: NacaArgs = args(input)?;
            let mode = if a.vertical_thickness { ThicknessMode::Vertical } else { ThicknessMode::Perpendicular };
            let foil = naca_with(&a.designation, 400, a.closed_te, mode)
                .map_err(|e| e.to_string())?
                .repanel(a.panels.clamp(20, MAX_PANELS));
            Ok(json!(AirfoilDto::from(&foil)))
        }
        "load_dat" => {
            let a: DatArgs = args(input)?;
            let mut foil = parse_dat(&a.text).map_err(|e| e.to_string())?.normalized();
            if a.panels > 0 {
                foil = foil.repanel(a.panels.clamp(20, MAX_PANELS));
            } else if foil.len() > MAX_PANELS + 1 {
                return Err(format!("too many points ({}); repanel to at most {MAX_PANELS}", foil.len()));
            }
            Ok(json!(AirfoilDto::from(&foil)))
        }
        "export_dat" => {
            let a: ExportArgs = args(input)?;
            let foil = Airfoil::new(a.name, a.x, a.y).map_err(|e| e.to_string())?;
            Ok(json!(to_selig(&foil)))
        }
        "inviscid" => {
            let a: InviscidArgs = args(input)?;
            if a.x.len() > MAX_PANELS + 1 {
                return Err("too many points".into());
            }
            let foil = Airfoil::new("", a.x, a.y).map_err(|e| e.to_string())?;
            let solver = PanelSolver::new(&foil).map_err(|_| "singular panel system (check geometry)".to_string())?;
            let out: Vec<Value> = a
                .alphas
                .iter()
                .map(|&al| {
                    let r = solver.solve(al);
                    json!({ "alpha": al, "cl": r.cl, "cm": r.cm, "cp": r.cp })
                })
                .collect();
            Ok(json!(out))
        }
        "atmosphere" => {
            let a: AtmoArgs = args(input)?;
            let s = isa_with_offset(a.altitude_m, a.delta_t).map_err(|_| format!("altitude out of range: {} m", a.altitude_m))?;
            Ok(json!({
                "temperature": s.temperature,
                "pressure": s.pressure,
                "density": s.density,
                "speedOfSound": s.speed_of_sound,
                "dynamicViscosity": s.dynamic_viscosity,
                "kinematicViscosity": s.kinematic_viscosity,
            }))
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naca_then_inviscid() {
        let f = dispatch("naca", json!({"designation": "0012", "panels": 120})).unwrap();
        assert_eq!(f["x"].as_array().unwrap().len(), 120);
        let r = dispatch("inviscid", json!({"x": f["x"], "y": f["y"], "alphas": [0.0, 4.0]})).unwrap();
        // Çift düğüm sayısında üst/alt panel sayısı bir farklı: simetri ~1e-5 düzeyinde
        assert!(r[0]["cl"].as_f64().unwrap().abs() < 1e-4);
        assert!((r[1]["cl"].as_f64().unwrap() - 0.483).abs() < 0.005);
    }

    #[test]
    fn errors_are_messages() {
        assert!(dispatch("naca", json!({"designation": "9x"})).is_err());
        assert!(dispatch("nope", json!({})).is_err());
        assert!(dispatch("atmosphere", json!({"altitudeM": 1e6})).is_err());
    }
}
