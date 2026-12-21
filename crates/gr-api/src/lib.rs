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
        // Kesit özellikleri veter çizgisine (hücum–firar kenarı) göre:
        // flaplı ya da döndürülmüş profilde de doğru kamber.
        let p = a.normalized().section_props();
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
struct EditArgs {
    name: String,
    x: Vec<f64>,
    y: Vec<f64>,
    #[serde(default = "one")]
    thickness_scale: f64,
    #[serde(default = "one")]
    camber_scale: f64,
    /// Flap açısı [°] (0: yok), mafsal x/c ve y/t
    #[serde(default)]
    flap_deg: f64,
    #[serde(default = "default_hinge")]
    hinge_x: f64,
    #[serde(default = "half")]
    hinge_y: f64,
    #[serde(default)]
    panels: usize,
}

fn yes() -> bool {
    true
}
fn half() -> f64 {
    0.5
}
fn default_hinge() -> f64 {
    0.75
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WingSectionArgs {
    y: f64,
    chord: f64,
    #[serde(default)]
    offset: f64,
    #[serde(default)]
    dihedral: f64,
    #[serde(default)]
    twist: f64,
    /// "naca:2412", "lib:e387" ya da boş (düz levha)
    #[serde(default)]
    airfoil: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WingArgs {
    sections: Vec<WingSectionArgs>,
    #[serde(default = "default_nc")]
    nc: usize,
    #[serde(default = "default_nhalf")]
    n_half: usize,
    #[serde(default)]
    alphas: Vec<f64>,
    /// Açıklık dağılımı istenen açı (verilmezse ilk açı)
    #[serde(default)]
    span_alpha: Option<f64>,
    #[serde(default)]
    x_ref: Option<f64>,
}

fn default_nc() -> usize {
    16
}
fn default_nhalf() -> usize {
    20
}

fn airfoil_spec(spec: &str) -> Result<Option<Airfoil>, String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Ok(None);
    }
    if let Some(d) = spec.strip_prefix("naca:") {
        // VLM yalnız kamber çizgisini kullanır; düşey modda kamber analitik olarak tam
        return naca_with(d.trim(), 200, false, ThicknessMode::Vertical).map(Some).map_err(|e| e.to_string());
    }
    if let Some(id) = spec.strip_prefix("lib:") {
        return gr_core::airfoil::db::get(id.trim()).map(|e| Some(e.airfoil())).ok_or_else(|| format!("airfoil not in library: {id}"));
    }
    Err(format!("unknown airfoil spec: {spec}"))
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
    #[serde(default)]
    mach: f64,
}

/// Kármán–Tsien geçerlilik aralığı (ses altı); daha yükseği reddedilir.
const MAX_MACH: f64 = 0.8;

fn check_mach(m: f64) -> Result<f64, String> {
    if m.is_finite() && (0.0..=MAX_MACH).contains(&m) {
        Ok(m)
    } else {
        Err(format!("Mach number out of range (0–{MAX_MACH}): {m}"))
    }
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
    #[serde(default)]
    mach: f64,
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
        o.mach = check_mach(self.mach)?;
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
        "edit_airfoil" => {
            let a: EditArgs = args(input)?;
            if !(a.thickness_scale > 0.0 && a.thickness_scale < 5.0) || !a.camber_scale.is_finite() || a.camber_scale.abs() > 10.0 {
                return Err("scale out of range".into());
            }
            if a.flap_deg.abs() > 45.0 {
                return Err("flap deflection must be within ±45°".into());
            }
            let base = Airfoil::new(a.name, a.x, a.y).map_err(|e| e.to_string())?;
            let mut foil = gr_core::airfoil::edit::scale_thickness_camber(&base, a.thickness_scale, a.camber_scale).map_err(|e| e.to_string())?;
            if (a.thickness_scale - 1.0).abs() > 1e-9 || (a.camber_scale - 1.0).abs() > 1e-9 {
                let p = foil.section_props();
                foil.name = format!("{} (t {:.1}%, m {:.1}%)", foil.name, p.max_thickness * 100.0, p.max_camber * 100.0);
            }
            if a.flap_deg != 0.0 {
                foil = gr_core::airfoil::edit::flap(&foil, a.hinge_x, a.hinge_y, a.flap_deg).map_err(|e| e.to_string())?;
            }
            let n = if a.panels > 0 { a.panels } else { base.len() };
            Ok(json!(AirfoilDto::from(&foil.repanel(n.clamp(20, MAX_PANELS)))))
        }
        "polar_summary" => {
            #[derive(Deserialize)]
            struct P {
                alpha: f64,
                cl: f64,
                cd: f64,
                cm: f64,
                #[serde(default = "yes")]
                converged: bool,
            }
            #[derive(Deserialize)]
            struct A {
                points: Vec<P>,
            }
            let a: A = args(input)?;
            let pts: Vec<gr_core::airfoil::polar::Pt> = a
                .points
                .iter()
                .filter(|p| p.converged)
                .map(|p| gr_core::airfoil::polar::Pt { alpha: p.alpha, cl: p.cl, cd: p.cd, cm: p.cm })
                .collect();
            let fin = |v: f64| if v.is_finite() { json!(v) } else { Value::Null };
            Ok(match gr_core::airfoil::polar::summarize(&pts) {
                None => Value::Null,
                Some(s) => json!({
                    "clMax": s.cl_max, "alphaClMax": s.alpha_cl_max, "stallInRange": s.stall_in_range,
                    "cdMin": s.cd_min, "clAtCdMin": s.cl_at_cd_min, "ldMax": s.ld_max, "alphaLdMax": s.alpha_ld_max,
                    "liftSlope": fin(s.lift_slope), "alphaZeroLift": fin(s.alpha_zero_lift), "cm0": fin(s.cm0),
                }),
            })
        }
        "wing_solve" => {
            use gr_core::wing::{vlm::Vlm, Section, Wing};
            let a: WingArgs = args(input)?;
            if a.sections.len() > 40 || a.alphas.len() > 100 {
                return Err("too many sections or angles".into());
            }
            let nc = a.nc.clamp(2, 40);
            let nh = a.n_half.clamp(2, 60);
            if nc * 2 * nh > 2400 {
                return Err("too many panels (nc × 2·n_half ≤ 2400)".into());
            }
            let mut secs = Vec::new();
            for s in &a.sections {
                if !(s.dihedral.abs() < 89.0 && s.twist.abs() < 45.0) {
                    return Err("dihedral or twist out of range".into());
                }
                secs.push(Section { y: s.y, chord: s.chord, offset: s.offset, dihedral_deg: s.dihedral, twist_deg: s.twist, airfoil: airfoil_spec(&s.airfoil)? });
            }
            let w = Wing::new("wing", secs).map_err(|e| format!("invalid wing: {e:?}"))?;
            let mut v = Vlm::new(&w, nc, nh).ok_or("singular VLM system (check geometry)")?;
            if let Some(x) = a.x_ref {
                v.x_ref = x;
            }
            let fin = |x: f64| if x.is_finite() { json!(x) } else { Value::Null };
            let pts: Vec<Value> = a
                .alphas
                .iter()
                .map(|&al| {
                    let r = v.solve(al);
                    json!({"alpha": al, "cl": r.cl, "cdi": r.cdi, "cm": r.cm, "e": fin(r.e)})
                })
                .collect();
            let sa = a.span_alpha.or(a.alphas.first().copied()).unwrap_or(0.0);
            let rs = v.solve(sa);
            let r = v.reference;
            let m = &v.mesh;
            let mesh_pts: Vec<[f64; 3]> = m.pts.clone();
            Ok(json!({
                "reference": {"area": r.area, "span": r.span, "mac": r.mac, "macXle": r.mac_x_le, "macY": r.mac_y, "aspectRatio": r.aspect_ratio, "sweepC4": r.sweep_c4_deg},
                "xRef": v.x_ref,
                "panels": v.panel_count(),
                "mesh": {"nc": m.nc, "ns": m.ns, "pts": mesh_pts},
                "points": pts,
                "span": {"alpha": sa, "y": rs.span_y, "cl": rs.span_cl, "clc": rs.span_clc, "ai": rs.span_ai_deg},
                "dcp": rs.dcp,
            }))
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
            let mach = check_mach(a.mach)?;
            let foil = Airfoil::new("", a.x, a.y).map_err(|e| e.to_string())?;
            let solver = PanelSolver::new(&foil).map_err(|_| "singular panel system (check geometry)".to_string())?;
            let cpc = gr_core::airfoil::compressible::Kt::new(mach).cp_critical();
            let out: Vec<Value> = a
                .alphas
                .iter()
                .map(|&al| {
                    let r = solver.solve_mach(al, mach);
                    let cpmin = r.cp.iter().cloned().fold(f64::INFINITY, f64::min);
                    let crit = if cpc.is_finite() { json!(cpc) } else { Value::Null };
                    json!({ "alpha": al, "cl": r.cl, "cm": r.cm, "cp": r.cp, "cpCritical": crit, "supersonic": cpmin < cpc })
                })
                .collect();
            Ok(json!(out))
        }
        "viscous" => {
            let a: ViscArgs = args(input)?;
            let foil = a.foil()?;
            let o = a.opts()?;
            let r = solve_viscous_robust(&foil, a.alpha, &o).map_err(|e| format!("{e:?}"))?;
            let inv = PanelSolver::new(&foil).map_err(|_| "singular panel system".to_string())?.solve_mach(a.alpha, o.mach);
            let mut v = point_json(&r);
            let cpc = gr_core::airfoil::compressible::Kt::new(o.mach).cp_critical();
            let cpmin = r.cp.iter().cloned().fold(f64::INFINITY, f64::min);
            v["cpCritical"] = if cpc.is_finite() { json!(cpc) } else { Value::Null };
            v["supersonic"] = json!(cpmin < cpc);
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

    #[test]
    fn edit_command() {
        let f = dispatch("naca", json!({"designation": "0012", "panels": 160})).unwrap();
        let e = dispatch("edit_airfoil", json!({"name": "n", "x": f["x"], "y": f["y"], "thicknessScale": 1.5, "panels": 160})).unwrap();
        assert!((e["maxThickness"].as_f64().unwrap() - 0.18).abs() < 0.002);
        let e = dispatch("edit_airfoil", json!({"name": "n", "x": f["x"], "y": f["y"], "flapDeg": 5.0})).unwrap();
        let r = dispatch("inviscid", json!({"x": e["x"], "y": e["y"], "alphas": [0.0]})).unwrap();
        assert!((r[0]["cl"].as_f64().unwrap() - 0.37).abs() < 0.02);
        assert!(dispatch("edit_airfoil", json!({"name": "n", "x": f["x"], "y": f["y"], "flapDeg": 60.0})).is_err());
    }

    #[test]
    fn polar_summary_naca0012() {
        let f = dispatch("naca", json!({"designation": "0012", "panels": 160})).unwrap();
        let alphas: Vec<f64> = (-2..=6).map(|a| a as f64).collect();
        let p = dispatch("polar", json!({"x": f["x"], "y": f["y"], "re": 1e6, "alphas": alphas, "xfoilMode": true})).unwrap();
        let s = dispatch("polar_summary", json!({"points": p})).unwrap();
        // XFOIL NACA 0012 Re 1e6: α0L = 0, dCl/dα ≈ 0.107/° (0–4°: 0.2142, 0.4278)
        let k = s["liftSlope"].as_f64().unwrap();
        assert!((k - 0.107).abs() < 0.006, "eğim {k}");
        assert!(s["alphaZeroLift"].as_f64().unwrap().abs() < 0.05);
        assert!(!s["stallInRange"].as_bool().unwrap());
    }

    #[test]
    fn flapped_camber_is_chord_relative() {
        let f = dispatch("naca", json!({"designation": "2412", "panels": 160})).unwrap();
        let e = dispatch("edit_airfoil", json!({"name": "n", "x": f["x"], "y": f["y"], "flapDeg": 10.0})).unwrap();
        let m = e["maxCamber"].as_f64().unwrap();
        assert!(m > 0.02 && m < 0.06, "kamber {m}");
    }

    #[test]
    fn mach_inputs() {
        let f = dispatch("naca", json!({"designation": "2412", "panels": 160})).unwrap();
        let r0 = dispatch("inviscid", json!({"x": f["x"], "y": f["y"], "alphas": [2.0]})).unwrap();
        let r5 = dispatch("inviscid", json!({"x": f["x"], "y": f["y"], "alphas": [2.0], "mach": 0.5})).unwrap();
        let k = r5[0]["cl"].as_f64().unwrap() / r0[0]["cl"].as_f64().unwrap();
        assert!(k > 1.15 && k < 1.25, "KT oranı {k}");
        assert!(!r5[0]["supersonic"].as_bool().unwrap());
        // M=0.75, α=6: emme tepesi sesüstü
        let rs = dispatch("inviscid", json!({"x": f["x"], "y": f["y"], "alphas": [6.0], "mach": 0.75})).unwrap();
        assert!(rs[0]["supersonic"].as_bool().unwrap());
        assert!(dispatch("inviscid", json!({"x": f["x"], "y": f["y"], "alphas": [0.0], "mach": 0.95})).is_err());
        let v = dispatch("viscous", json!({"x": f["x"], "y": f["y"], "re": 1e6, "alpha": 2.0, "mach": 0.3, "xfoilMode": true})).unwrap();
        assert!(v["converged"].as_bool().unwrap());
    }

    #[test]
    fn wing_command() {
        let r = dispatch("wing_solve", json!({
            "sections": [{"y": 0.0, "chord": 1.0, "airfoil": "naca:0012"}, {"y": 3.0, "chord": 1.0, "airfoil": "naca:0012"}],
            "nc": 12, "nHalf": 20, "alphas": [0.0, 5.0]
        })).unwrap();
        assert!((r["reference"]["aspectRatio"].as_f64().unwrap() - 6.0).abs() < 1e-9);
        let cl = r["points"][1]["cl"].as_f64().unwrap();
        assert!((cl - 0.37).abs() < 0.01, "CL {cl}");
        assert!(r["points"][0]["cl"].as_f64().unwrap().abs() < 1e-6);
        assert!(dispatch("wing_solve", json!({"sections": [{"y": 0.0, "chord": 1.0}, {"y": 3.0, "chord": 1.0, "airfoil": "lib:nonexistent"}]})).is_err());
    }
}
