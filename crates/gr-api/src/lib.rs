//! Arayüz komutları. Her komut JSON girdi alır, JSON çıktı verir.
//! Tauri (`call`) ve geliştirme sunucusu (`/api/<komut>`) aynı `dispatch`'i kullanır.

use gr_core::airfoil::{
    io::{parse_dat, to_selig},
    naca::{naca_with, ThicknessMode},
    panel::PanelSolver,
    viscous::{solve_polar, solve_viscous_robust, SurfaceData, ViscousOptions, ViscousResult},
    Airfoil,
};
use gr_core::bl::closure::{CFFAC_CALIBRATED, CFFAC_XFOIL};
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
struct LibSearchArgs {
    #[serde(default)]
    query: String,
    #[serde(default = "default_limit")]
    limit: usize,
    /// Kalınlık / veter aralığı (ör. 0.08–0.14); verilmezse sınırsız.
    #[serde(default)]
    t_min: Option<f64>,
    #[serde(default)]
    t_max: Option<f64>,
}

fn default_limit() -> usize {
    200
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibLoadArgs {
    id: String,
    #[serde(default)]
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViscArgs {
    x: Vec<f64>,
    y: Vec<f64>,
    re: f64,
    #[serde(default = "default_ncrit")]
    ncrit: f64,
    #[serde(default = "one")]
    xtr_upper: f64,
    #[serde(default = "one")]
    xtr_lower: f64,
    #[serde(default)]
    xfoil_mode: bool,
    #[serde(default)]
    alpha: f64,
    #[serde(default)]
    alphas: Vec<f64>,
}

fn default_ncrit() -> f64 {
    9.0
}
fn one() -> f64 {
    1.0
}

impl ViscArgs {
    fn opts(&self) -> Result<ViscousOptions, String> {
        if !(self.re.is_finite() && (1e3..=1e9).contains(&self.re)) {
            return Err(format!("Reynolds number out of range (1e3–1e9): {}", self.re));
        }
        let mut o = ViscousOptions::new(self.re);
        o.ncrit = self.ncrit.clamp(0.5, 20.0);
        o.xtr_upper = self.xtr_upper.clamp(0.0, 1.0);
        o.xtr_lower = self.xtr_lower.clamp(0.0, 1.0);
        o.cffac = if self.xfoil_mode { CFFAC_XFOIL } else { CFFAC_CALIBRATED };
        Ok(o)
    }
    fn foil(&self) -> Result<Airfoil, String> {
        if self.x.len() > MAX_PANELS + 1 {
            return Err("too many points".into());
        }
        Airfoil::new("", self.x.clone(), self.y.clone()).map_err(|e| e.to_string())
    }
}

fn surf_json(s: &SurfaceData) -> Value {
    json!({ "x": s.x, "ue": s.ue, "theta": s.theta, "dstar": s.dstar, "cf": s.cf, "hk": s.hk })
}

fn point_json(r: &ViscousResult) -> Value {
    json!({
        "alpha": r.alpha_deg, "cl": r.cl, "cd": r.cd, "cdf": r.cdf, "cdp": r.cdp, "cm": r.cm,
        "xtrUpper": r.xtr_upper, "xtrLower": r.xtr_lower, "converged": r.converged, "iterations": r.iterations,
    })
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
        "lib_search" => {
            let a: LibSearchArgs = args(input)?;
            let hits: Vec<_> = gr_core::airfoil::db::search(&a.query)
                .into_iter()
                .filter(|e| a.t_min.is_none_or(|t| e.thickness >= t) && a.t_max.is_none_or(|t| e.thickness <= t))
                .collect();
            let items: Vec<Value> = hits
                .iter()
                .take(a.limit.min(1000))
                .map(|e| json!({"id": e.id, "title": e.title, "t": e.thickness, "tx": e.thickness_x, "m": e.camber, "mx": e.camber_x}))
                .collect();
            Ok(json!({"total": hits.len(), "items": items}))
        }
        "lib_load" => {
            let a: LibLoadArgs = args(input)?;
            let e = gr_core::airfoil::db::get(&a.id).ok_or_else(|| format!("airfoil not in library: {}", a.id))?;
            let mut foil = e.airfoil().normalized();
            // Kütüphane dosyaları çok sık noktalı olabilir: varsayılan olarak yeniden panelle.
            let n = if a.panels > 0 { a.panels } else { 160 };
            if a.panels > 0 || foil.len() > MAX_PANELS + 1 {
                foil = foil.repanel(n.clamp(20, MAX_PANELS));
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
        "viscous" => {
            let a: ViscArgs = args(input)?;
            let foil = a.foil()?;
            let o = a.opts()?;
            let r = solve_viscous_robust(&foil, a.alpha, &o).map_err(|e| format!("{e:?}"))?;
            let inv = PanelSolver::new(&foil).map_err(|_| "singular panel system".to_string())?.solve(a.alpha);
            let mut v = point_json(&r);
            v["cp"] = json!(r.cp);
            v["cpInviscid"] = json!(inv.cp);
            v["upper"] = surf_json(&r.upper);
            v["lower"] = surf_json(&r.lower);
            v["wake"] = surf_json(&r.wake);
            Ok(v)
        }
        "polar" => {
            let a: ViscArgs = args(input)?;
            if a.alphas.is_empty() || a.alphas.len() > 200 {
                return Err("1–200 angles required".into());
            }
            let foil = a.foil()?;
            let o = a.opts()?;
            let pts: Vec<Value> = solve_polar(&foil, &a.alphas, &o)
                .iter()
                .filter_map(|r| r.as_ref().ok())
                .map(point_json)
                .collect();
            Ok(json!(pts))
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
        assert!(r[0]["cl"].as_f64().unwrap().abs() < 3e-4);
        assert!((r[1]["cl"].as_f64().unwrap() - 0.483).abs() < 0.005);
    }

    #[test]
    fn viscous_and_polar() {
        let f = dispatch("naca", json!({"designation": "2412", "panels": 160})).unwrap();
        let v = dispatch("viscous", json!({"x": f["x"], "y": f["y"], "re": 1e6, "alpha": 4.0, "xfoilMode": true})).unwrap();
        assert!(v["converged"].as_bool().unwrap());
        let cd = v["cd"].as_f64().unwrap();
        assert!(cd > 0.006 && cd < 0.008, "{cd}");
        let p = dispatch("polar", json!({"x": f["x"], "y": f["y"], "re": 1e6, "alphas": [0.0, 2.0, 4.0]})).unwrap();
        assert_eq!(p.as_array().unwrap().len(), 3);
        assert!(dispatch("viscous", json!({"x": f["x"], "y": f["y"], "re": 1.0})).is_err());
    }

    #[test]
    fn errors_are_messages() {
        assert!(dispatch("naca", json!({"designation": "9x"})).is_err());
        assert!(dispatch("nope", json!({})).is_err());
        assert!(dispatch("atmosphere", json!({"altitudeM": 1e6})).is_err());
    }

    #[test]
    fn library_commands() {
        let r = dispatch("lib_search", json!({"query": "e387"})).unwrap();
        let v = r;
        assert_eq!(v["items"][0]["id"], "e387");
        let r = dispatch("lib_search", json!({"tMin": 0.2, "tMax": 0.21, "limit": 5})).unwrap();
        let v = r;
        assert!(v["total"].as_u64().unwrap() > 5 && v["items"].as_array().unwrap().len() == 5);
        let r = dispatch("lib_load", json!({"id": "clarky", "panels": 120})).unwrap();
        let v = r;
        let n = v["x"].as_array().unwrap().len();
        assert!((120..=121).contains(&n), "n={n}");
    }
}
