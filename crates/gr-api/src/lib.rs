//! Arayüz komutları. Her komut JSON girdi alır, JSON çıktı verir.
//! Tauri (`call`) ve geliştirme sunucusu (`/api/<komut>`) aynı `dispatch`'i kullanır.

mod flow;
mod systems;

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
struct SurfaceArgs {
    #[serde(default)]
    name: String,
    /// "wing" | "htail" (simetrik) ya da "fin" (dikey, tek taraflı)
    kind: String,
    sections: Vec<WingSectionArgs>,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    z: f64,
    #[serde(default)]
    incidence: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ControlArgs {
    /// "elevator" | "aileron" | "rudder"
    kind: String,
    hinge: f64,
    #[serde(default)]
    eta0: f64,
    eta1: f64,
    #[serde(default)]
    deflection: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InertiaArgs {
    ixx: f64,
    iyy: f64,
    izz: f64,
    #[serde(default)]
    ixz: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FuselageArgs {
    length: f64,
    width: f64,
    height: f64,
    #[serde(default = "one")]
    roundness: f64,
    #[serde(default = "default_laminar")]
    laminar: f64,
}

fn default_laminar() -> f64 {
    0.1
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaneArgs {
    surfaces: Vec<SurfaceArgs>,
    /// 3B görünüm için akış çizgisi sayısı (yüzey başına üst/alt); 0 = yok
    #[serde(default)]
    flow_lines: usize,
    #[serde(default)]
    fuselage: Option<FuselageArgs>,
    /// İniş takımı, anten vb. ek sürükleme alanı [m²]
    #[serde(default)]
    extra_cda: f64,
    /// Girişim sürüklemesi: profil + gövde toplamının kesri
    #[serde(default)]
    interference: f64,
    #[serde(default)]
    controls: Vec<ControlArgs>,
    /// Uçuş hızı [m/s]: dümenle denge, Reynolds ve modlar için
    #[serde(default = "default_speed")]
    speed: f64,
    /// Profil sürüklemesi (viskoz polarlar) eklensin mi
    #[serde(default)]
    viscous: bool,
    #[serde(default = "default_ncrit")]
    ncrit: f64,
    /// Verilmezse kütle ve boyutlardan kestirilir
    #[serde(default)]
    inertia: Option<InertiaArgs>,
    #[serde(default = "default_nc")]
    nc: usize,
    #[serde(default = "default_nhalf")]
    n_half: usize,
    #[serde(default)]
    alphas: Vec<f64>,
    #[serde(default)]
    span_alpha: Option<f64>,
    #[serde(default)]
    x_ref: Option<f64>,
    #[serde(default)]
    beta: f64,
    #[serde(default)]
    altitude: f64,
    #[serde(default)]
    mass: Option<f64>,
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
    /// "vlm" (viskoz olmayan), "vlm_visc" (VLM + profil sürüklemesi), "llt"
    #[serde(default = "default_method")]
    method: String,
    #[serde(default = "default_speed")]
    speed: f64,
    #[serde(default)]
    altitude: f64,
    #[serde(default = "default_ncrit")]
    ncrit: f64,
    #[serde(default)]
    xfoil_mode: bool,
    /// Yan kayma [°]
    #[serde(default)]
    beta: f64,
    /// Yer etkisi: kök hücum kenarının yerden yüksekliği [m]
    #[serde(default)]
    ground_height: Option<f64>,
    /// Kütle [kg]: her açı için seviye uçuş hızı
    #[serde(default)]
    mass: Option<f64>,
}

fn default_method() -> String {
    "vlm".into()
}
fn default_speed() -> f64 {
    20.0
}

/// Profil polar önbelleği: aynı profil/Re/Ncrit/model için yeniden hesaplanmaz.
static POLAR_CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Option<gr_core::wing::polars::PolarTable>>>> = std::sync::OnceLock::new();

/// Kanadın Re aralığını kapsayan Re değerleri (1–3, iki anlamlı basamağa yuvarlı)
fn re_grid(re_min: f64, re_max: f64) -> Vec<f64> {
    let r2 = |r: f64| {
        let e = 10f64.powf(r.log10().floor() - 1.0);
        (r / e).round() * e
    };
    let (a, b) = (re_min.max(3e4), re_max.max(3e4));
    if b / a < 1.6 {
        vec![r2((a * b).sqrt())]
    } else {
        vec![r2(a), r2((a * b).sqrt()), r2(b)]
    }
}

fn polar_set(spec: &str, af: &Airfoil, res: &[f64], base: &ViscousOptions) -> Result<gr_core::wing::polars::PolarSet, String> {
    use gr_core::wing::polars::{PolarSet, PolarTable};
    let alphas: Vec<f64> = (-12..=18).map(|a| a as f64).collect();
    let cache = POLAR_CACHE.get_or_init(Default::default);
    let key = |re: f64| format!("{spec}|{re:.0}|{:.2}|{:?}|{:.2}", base.ncrit, base.cffac, base.mach);
    // Eksik Re tabloları koşut hesaplanır
    let missing: Vec<f64> = {
        let c = cache.lock().unwrap();
        res.iter().copied().filter(|&re| !c.contains_key(&key(re))).collect()
    };
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    for part in missing.chunks(cores.max(1)) {
        std::thread::scope(|s| {
            for &re in part {
                let (alphas, key) = (&alphas, &key);
                s.spawn(move || {
                    let t = PolarTable::build(af, re, base, alphas);
                    cache.lock().unwrap().insert(key(re), t);
                });
            }
        });
    }
    let tabs: Vec<PolarTable> = {
        let c = cache.lock().unwrap();
        res.iter().filter_map(|&re| c.get(&key(re)).cloned().flatten()).collect()
    };
    PolarSet::new(tabs).ok_or_else(|| format!("no converged polar points for airfoil {spec}"))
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
        "flow_field" | "heat" => flow::dispatch(cmd, input),
        "prop" | "powertrain" | "copter" | "performance" | "mission" | "suggest" => systems::dispatch(cmd, input),
        "export_dxf" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct A {
                name: String,
                x: Vec<f64>,
                y: Vec<f64>,
                chord_mm: f64,
                #[serde(default)]
                polyline: bool,
                /// "dxf" | "xyz" (SolidWorks: XYZ noktalarından eğri)
                #[serde(default)]
                format: String,
            }
            let a: A = args(input)?;
            if !(a.chord_mm.is_finite() && a.chord_mm > 0.0 && a.chord_mm < 1e5) {
                return Err("chord must be positive (mm)".into());
            }
            let f = Airfoil::new(&a.name, a.x, a.y).map_err(|e| e.to_string())?;
            Ok(json!(if a.format == "xyz" { gr_core::airfoil::dxf::xyz(&f, a.chord_mm) } else { gr_core::airfoil::dxf::dxf(&f, a.chord_mm, a.polyline) }))
        }
        "plane_solve" => {
            use gr_core::wing::dynamics;
            use gr_core::wing::plane::{Control, Kind, Plane, State, Surface};
            use gr_core::wing::{Section, Wing};
            let a: PlaneArgs = args(input)?;
            if a.surfaces.is_empty() || a.surfaces.len() > 8 || a.alphas.len() > 100 {
                return Err("1 to 8 surfaces and at most 100 angles".into());
            }
            if a.surfaces[0].kind == "fin" {
                return Err("the first surface must be the main wing".into());
            }
            let nc = a.nc.clamp(2, 30);
            let nh = a.n_half.clamp(2, 40);
            let mut surfaces = Vec::new();
            for (i, s) in a.surfaces.iter().enumerate() {
                if s.sections.len() > 40 {
                    return Err("too many sections".into());
                }
                let kind = match s.kind.as_str() {
                    "wing" | "htail" => Kind::Symmetric,
                    "fin" => Kind::Fin,
                    _ => return Err(format!("unknown surface kind: {}", s.kind)),
                };
                if !(s.incidence.is_finite() && s.incidence.abs() <= 20.0 && s.x.is_finite() && s.z.is_finite()) {
                    return Err("surface position or incidence out of range".into());
                }
                let mut secs = Vec::new();
                for t in &s.sections {
                    if !(t.dihedral.abs() < 89.0 && t.twist.abs() < 45.0) {
                        return Err("dihedral or twist out of range".into());
                    }
                    secs.push(Section { y: t.y, chord: t.chord, offset: t.offset, dihedral_deg: t.dihedral, twist_deg: t.twist, airfoil: airfoil_spec(&t.airfoil)? });
                }
                let name = if s.name.is_empty() { format!("surface {}", i + 1) } else { s.name.clone() };
                let wing = Wing::new(name.clone(), secs).map_err(|e| format!("invalid surface {name}: {e:?}"))?;
                surfaces.push(Surface { name, kind, wing, pos: [s.x, 0.0, s.z], incidence_deg: s.incidence });
            }
            let total: usize = surfaces.iter().map(|s| if s.kind == Kind::Fin { nc * nh } else { 2 * nc * nh }).sum();
            if total > 3000 {
                return Err("too many panels (≤ 3000)".into());
            }
            if !(a.beta.is_finite() && a.beta.abs() <= 30.0) {
                return Err("sideslip out of range (±30°)".into());
            }
            let mut p = Plane::new(surfaces, nc, nh).ok_or("singular VLM system (check geometry: overlapping surfaces?)")?;
            let (mut defl, mut kinds): (Vec<f64>, Vec<String>) = (vec![], vec![]);
            if let Some(x) = a.x_ref {
                p.x_ref = x;
            }
            if !(a.speed.is_finite() && a.speed > 0.0 && a.speed < 300.0) {
                return Err("speed out of range (0–300 m/s)".into());
            }
            let atm = isa_with_offset(a.altitude, 0.0).map_err(|_| "altitude out of range".to_string())?;
            let (rho, nu) = (atm.density, atm.kinematic_viscosity);
            let area = p.reference.area;
            let mut elevator = None;
            for c in &a.controls {
                if !(c.hinge > 0.05 && c.hinge < 0.98 && c.eta0 >= 0.0 && c.eta1 <= 1.0 && c.eta0 < c.eta1 && c.deflection.abs() <= 40.0) {
                    return Err("control surface out of range (hinge 0.05–0.98, span 0–1, deflection ±40°)".into());
                }
                let find = |k: &str| a.surfaces.iter().position(|s| s.kind == k);
                let surface = match c.kind.as_str() {
                    "elevator" => find("htail"),
                    "aileron" => Some(0),
                    "rudder" => find("fin"),
                    _ => return Err(format!("unknown control: {}", c.kind)),
                };
                let Some(surface) = surface else { continue };
                if c.kind == "elevator" {
                    elevator = Some(defl.len());
                }
                p.add_control(Control { surface, hinge: c.hinge, eta0: c.eta0, eta1: c.eta1, antisymmetric: c.kind == "aileron" });
                defl.push(c.deflection);
                kinds.push(c.kind.clone());
            }
            let mut warnings: Vec<&str> = Vec::new();
            // Profil polarları (yüzey × bölüm)
            let mut sets = Vec::new();
            if a.viscous {
                let mut base = ViscousOptions::new(1e6);
                base.ncrit = a.ncrit.clamp(0.5, 20.0);
                base.cffac = CFFAC_CALIBRATED;
                let mach = a.speed / atm.speed_of_sound;
                base.mach = if mach > 0.1 { mach.min(0.7) } else { 0.0 };
                for (s, sa) in p.surfaces.iter().zip(&a.surfaces) {
                    let ch: Vec<f64> = s.wing.sections.iter().map(|s| s.chord).filter(|&c| c > 0.0).collect();
                    let (lo, hi) = (ch.iter().cloned().fold(f64::INFINITY, f64::min), ch.iter().cloned().fold(0.0, f64::max));
                    let res = re_grid(a.speed * lo / nu, a.speed * hi / nu);
                    let mut v = Vec::new();
                    for (sec, t) in s.wing.sections.iter().zip(&sa.sections) {
                        let af = sec.airfoil.as_ref().ok_or("profile drag needs an airfoil in every section")?;
                        let set = polar_set(t.airfoil.trim(), af, &res, &base)?;
                        if set.tables.len() < res.len() && !warnings.contains(&"polar_missing") {
                            warnings.push("polar_missing");
                        }
                        v.push(set);
                    }
                    sets.push(v);
                }
            }
            if !(a.extra_cda.is_finite() && a.extra_cda >= 0.0 && (0.0..=1.0).contains(&a.interference)) {
                return Err("extra drag area must be ≥ 0 and interference 0–1".into());
            }
            let mut cd_body = a.extra_cda / area;
            let mut body = Value::Null;
            if let Some(f) = &a.fuselage {
                if ![f.length, f.width, f.height].iter().all(|v| v.is_finite() && *v > 0.0) || f.length < f.width.max(f.height) {
                    return Err("fuselage length, width and height must be positive, length the largest".into());
                }
                if f.length > 100.0 {
                    return Err(format!("fuselage length out of range (0–100 m): {}", f.length));
                }
                let f = gr_core::wing::fuselage::Fuselage { length: f.length, width: f.width, height: f.height, roundness: f.roundness, laminar: f.laminar };
                let cda = f.cda(a.speed, nu);
                p.body = f.moment_slopes(area, p.reference.mac, p.reference.span);
                cd_body += cda / area * (1.0 + a.interference);
                body = json!({"cda": cda, "cd": cda / area, "wetted": f.wetted(), "formFactor": f.form_factor(), "cmAlpha": p.body.0, "cnBeta": p.body.1});
            }
            // CDv: profil + gövde + girişim + ek alanlar
            let drag = |r: &gr_core::wing::plane::PlaneResult| if a.viscous { let (d, n) = p.profile_drag(r, &sets, a.speed, nu); (Some(d * (1.0 + a.interference) + cd_body), n) } else { (None, 0) };
            let cl_max = if a.viscous { p.cl_max_critical(&sets[0], a.speed, nu, elevator) } else { None };
            let level_speed = |cl: f64| -> Value {
                match a.mass {
                    Some(m) if m > 0.0 && cl > 1e-6 => json!((2.0 * m * 9.80665 / (rho * area * cl)).sqrt()),
                    _ => Value::Null,
                }
            };
            let alphas = if a.alphas.is_empty() { vec![0.0, 2.0, 4.0, 6.0, 8.0] } else { a.alphas.clone() };
            let fin = |v: f64| if v.is_finite() { json!(v) } else { Value::Null };
            let at_state = |al: f64, beta: f64| p.solve_state(&State { alpha_deg: al, beta_deg: beta, deflections: defl.clone(), ..Default::default() });
            let res: Vec<_> = alphas.iter().map(|&al| at_state(al, a.beta)).collect();
            let points: Vec<Value> = res
                .iter()
                .map(|r| {
                    let (cdv, stalled) = drag(r);
                    json!({"alpha": r.alpha_deg, "cl": r.cl, "cdi": r.cdi, "cdv": cdv, "cd": cdv.map(|d| d + r.cdi), "stalled": stalled,
                    "cm": r.cm, "cy": r.cy, "cRoll": r.c_roll, "cn": r.cn,
                    "e": fin(r.e), "surfCl": r.surface_cl, "surfCm": r.surface_cm, "speed": level_speed(r.cl)})
                })
                .collect();
            // Denge (Cm = 0): VLM doğrusal → iki nokta yeter; β = 0'da
            let r0 = at_state(0.0, 0.0);
            let st = p.stability(0.0);
            let trim = if st.cm_alpha.abs() > 1e-9 {
                // Cm(α) = Cm(0) + Cmα·α (Cmα 1/rad)
                // ve birkaç kiriş adımı: büyük α'da Cm(α) doğrudan sapar
                let mut at = (-r0.cm / st.cm_alpha).to_degrees();
                let mut rt = at_state(at, 0.0);
                for _ in 0..4 {
                    if rt.cm.abs() < 1e-7 || !(at.abs() <= 45.0) {
                        break;
                    }
                    at -= (rt.cm / st.cm_alpha).to_degrees();
                    rt = at_state(at, 0.0);
                }
                if at.abs() <= 25.0 { json!({"alpha": at, "cl": rt.cl, "cdi": rt.cdi, "speed": level_speed(rt.cl)}) } else { Value::Null }
            } else {
                Value::Null
            };
            let sa = a.span_alpha.unwrap_or(alphas[alphas.len() / 2]);
            let rs = at_state(sa, a.beta);
            let lines = if a.flow_lines > 0 {
                let r3 = |v: f64| (v * 1e4).round() / 1e4;
                json!(p.streamlines(&rs, a.flow_lines.min(30), a.beta).iter().map(|l| l.iter().map(|q| q.map(r3)).collect::<Vec<_>>()).collect::<Vec<_>>())
            } else {
                json!([])
            };
            // Yerel h: düz levha, geçiş Re_x = 5·10⁵ (laminer 0.332, türbülanslı 0.0296)
            let gas = gr_core::airfoil::field::Gas::air(atm.density, atm.dynamic_viscosity, atm.temperature);
            let heat: Vec<f64> = p
                .panel_run()
                .iter()
                .map(|x| {
                    let re = a.speed * x / gas.nu;
                    let nu = if re < 5e5 { 0.332 * re.sqrt() } else { 0.0296 * re.powf(0.8) } * gas.pr.powf(1.0 / 3.0);
                    (nu * gas.k / x * 10.0).round() / 10.0
                })
                .collect();
            let quads: Vec<Value> = p.panel_quads().iter().zip(&rs.dcp).map(|(q, d)| json!({"p": q, "dcp": d})).collect();
            // Verilen hızda düz uçuş: irtifa dümeniyle (α, δe)
            let mass = a.mass.filter(|m| *m > 0.0 && m.is_finite());
            let qs = 0.5 * rho * a.speed * a.speed * area;
            let mut level = Value::Null;
            // Modların alınacağı denge: önce dümenle, yoksa sabit geometri
            let mut op: Option<(State, f64)> = None;
            if let (Some(m), Some(k)) = (mass, elevator) {
                let cl = m * 9.80665 / qs;
                let trimmed = {
                    // Diğer kumandalar 0: simetrik uçuş
                    p.trim(cl, k)
                };
                match trimmed {
                    Some((al, de)) if al.abs() < 25.0 && de.abs() < 35.0 => {
                        let mut d = vec![0.0; defl.len()];
                        d[k] = de;
                        let s = State { alpha_deg: al, deflections: d, ..Default::default() };
                        let r = p.solve_state(&s);
                        let (cdv, stalled) = drag(&r);
                        let cd = r.cdi + cdv.unwrap_or(0.0);
                        level = json!({"speed": a.speed, "alpha": al, "elevator": de, "cl": cl, "cdi": r.cdi, "cdv": cdv, "stalled": stalled,
                            "ld": cl / cd, "drag": qs * cd, "power": qs * cd * a.speed});
                        if stalled > 0 {
                            warnings.push("trim_stalled");
                        }
                        op = Some((s, a.speed));
                    }
                    _ => warnings.push("no_elevator_trim"),
                }
            } else if let (Some(v), Some(al)) = (trim["speed"].as_f64(), trim["alpha"].as_f64()) {
                op = Some((State { alpha_deg: al, deflections: vec![0.0; defl.len()], ..Default::default() }, v));
            }
            let mut dynamics_out = Value::Null;
            if let (Some(m), Some((s, v))) = (mass, &op) {
                let rf = &p.reference;
                let est = a.inertia.is_none();
                let i = match &a.inertia {
                    Some(i) => dynamics::Inertia { mass: m, ixx: i.ixx, iyy: i.iyy, izz: i.izz, ixz: i.ixz },
                    None => {
                        // Raymer, tek motorlu pervaneli: R̄x 0.25, R̄y 0.38, R̄z 0.39
                        let quads = p.panel_quads();
                        let xs = quads.iter().flatten().map(|q| q[0]);
                        let len = (xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min)).max(a.fuselage.as_ref().map_or(0.0, |f| f.length));
                        let i = |d: f64, r: f64| m * (d * r / 2.0).powi(2);
                        dynamics::Inertia { mass: m, ixx: i(rf.span, 0.25), iyy: i(len, 0.38), izz: i(0.5 * (rf.span + len), 0.39), ixz: 0.0 }
                    }
                };
                if !(i.ixx > 0.0 && i.iyy > 0.0 && i.izz > 0.0 && i.ixx * i.izz > i.ixz * i.ixz) {
                    return Err("moments of inertia must be positive".into());
                }
                let d = dynamics::derivatives(&p, s, |r| r.cdi + drag(r).0.unwrap_or(0.0));
                let (lon, lat) = dynamics::matrices(&d, &i, s.alpha_deg.to_radians(), *v, rho, rf.area, rf.span, rf.mac);
                let out = |md: Vec<dynamics::Mode>| -> Vec<Value> {
                    md.iter()
                        .map(|q| {
                            let wn = q.re.hypot(q.im);
                            json!({"name": q.name, "re": q.re, "im": q.im, "freq": if q.im > 0.0 { json!(q.im / std::f64::consts::TAU) } else { Value::Null },
                                "zeta": if q.im > 0.0 { json!(-q.re / wn) } else { Value::Null },
                                // Yarıya inme (kararsızsa iki katına çıkma) süresi
                                "tHalf": if q.re.abs() > 1e-9 { json!(std::f64::consts::LN_2 / q.re.abs()) } else { Value::Null }})
                        })
                        .collect()
                };
                dynamics_out = json!({"speed": v, "alpha": s.alpha_deg, "inertiaEstimated": est,
                    "inertia": {"ixx": i.ixx, "iyy": i.iyy, "izz": i.izz, "ixz": i.ixz},
                    "longitudinal": out(dynamics::modes(&lon, true)), "lateral": out(dynamics::modes(&lat, false)),
                    "derivatives": {"clQ": d.cl_q, "cmQ": d.cm_q, "cyP": d.lat[0][1], "clP": d.lat[1][1], "cnP": d.lat[2][1],
                        "cyR": d.lat[0][2], "clR": d.lat[1][2], "cnR": d.lat[2][2]}});
            }
            // Kumanda etkinlikleri, derece başına
            let ctl: Vec<Value> = kinds
                .iter()
                .enumerate()
                .map(|(k, n)| {
                    let f = |x: f64| {
                        let mut d = vec![0.0; kinds.len()];
                        d[k] = x;
                        p.solve_state(&State { deflections: d, ..Default::default() })
                    };
                    let (u, w) = (f(1.0), f(-1.0));
                    json!({"kind": n, "cl": (u.cl - w.cl) / 2.0, "cm": (u.cm - w.cm) / 2.0, "cy": (u.cy - w.cy) / 2.0, "cRoll": (u.c_roll - w.c_roll) / 2.0, "cn": (u.cn - w.cn) / 2.0})
                })
                .collect();
            if st.static_margin < 0.0 {
                warnings.push("statically_unstable");
            }
            if st.cn_beta < 0.0 && p.surfaces.iter().any(|s| s.kind == Kind::Fin) {
                warnings.push("directionally_unstable");
            }
            let r = &p.reference;
            Ok(json!({
                "reference": {"area": r.area, "span": r.span, "mac": r.mac, "macXLe": r.mac_x_le, "macY": r.mac_y, "aspectRatio": r.aspect_ratio},
                "xRef": p.x_ref, "panels": p.panel_count(), "rho": rho, "beta": a.beta,
                "surfaces": p.surfaces.iter().map(|s| json!({"name": s.name, "fin": s.kind == Kind::Fin})).collect::<Vec<_>>(),
                "points": points,
                "stability": {"clAlpha": st.cl_alpha, "cmAlpha": st.cm_alpha, "xNp": st.x_np, "staticMargin": st.static_margin,
                    "cyBeta": st.cy_beta, "clBeta": st.cl_beta, "cnBeta": st.cn_beta},
                "trim": trim, "fuselage": body, "clMax": cl_max.map(|c| json!({"alpha": c.0, "cl": c.1})), "level": level, "dynamics": dynamics_out, "controls": ctl,
                "view": {"alpha": sa, "quads": quads, "lines": lines, "heat": heat},
                "warnings": warnings,
            }))
        }
        "wing_solve" => {
            use gr_core::wing::{llt, vlm::Vlm, Section, Wing};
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
            if !(a.beta.is_finite() && a.beta.abs() <= 30.0) {
                return Err("sideslip out of range (±30°)".into());
            }
            if let Some(h) = a.ground_height {
                if !(h.is_finite() && h > 0.0) {
                    return Err("ground height must be positive".into());
                }
            }
            let mut v = Vlm::with_ground(&w, nc, nh, a.ground_height).ok_or("singular VLM system (check geometry)")?;
            if let Some(x) = a.x_ref {
                v.x_ref = x;
            }
            let viscous = a.method != "vlm";
            let rho = isa_with_offset(a.altitude, 0.0).map_err(|_| "altitude out of range".to_string())?.density;
            let level_speed = |cl: f64| -> Value {
                match a.mass {
                    Some(m) if m > 0.0 && cl > 1e-6 => json!((2.0 * m * 9.80665 / (rho * v.reference.area * cl)).sqrt()),
                    _ => Value::Null,
                }
            };
            let mut warnings: Vec<&str> = Vec::new();
            if a.method == "llt" && (a.beta != 0.0 || a.ground_height.is_some()) {
                warnings.push("llt_ignores_beta_ground");
            }
            // Viskoz yöntemler: atmosfer, Re aralığı, profil polarları
            let mut sets = Vec::new();
            let (mut nu, mut mach) = (1.0, 0.0);
            let mut polar_info = Vec::new();
            if viscous {
                if !(a.speed.is_finite() && a.speed > 0.0 && a.speed < 300.0) {
                    return Err("speed out of range (0–300 m/s)".into());
                }
                let atm = isa_with_offset(a.altitude, 0.0).map_err(|_| "altitude out of range".to_string())?;
                nu = atm.kinematic_viscosity;
                mach = a.speed / atm.speed_of_sound;
                let chords: Vec<f64> = w.sections.iter().map(|s| s.chord).filter(|&c| c > 0.0).collect();
                let cmin = chords.iter().cloned().fold(f64::INFINITY, f64::min);
                let cmax = chords.iter().cloned().fold(0.0, f64::max);
                let res = re_grid(a.speed * cmin / nu, a.speed * cmax / nu);
                let mut base = ViscousOptions::new(1e6);
                base.ncrit = a.ncrit.clamp(0.5, 20.0);
                base.cffac = if a.xfoil_mode { CFFAC_XFOIL } else { CFFAC_CALIBRATED };
                base.mach = if mach > 0.1 { mach.min(0.7) } else { 0.0 };
                for (s, sa) in w.sections.iter().zip(&a.sections) {
                    let af = s.airfoil.as_ref().ok_or("viscous analysis needs an airfoil in every section")?;
                    let set = polar_set(sa.airfoil.trim(), af, &res, &base)?;
                    if set.tables.len() < res.len() && !warnings.contains(&"polar_missing") {
                        warnings.push("polar_missing");
                    }
                    polar_info.push(json!({
                        "airfoil": sa.airfoil, "re": set.tables.iter().map(|t| t.re).collect::<Vec<_>>(),
                        "clMax": set.tables.iter().map(|t| t.cl.iter().cloned().fold(f64::MIN, f64::max)).collect::<Vec<_>>(),
                        "alphaRange": set.tables.iter().map(|t| [t.alpha[0], *t.alpha.last().unwrap()]).collect::<Vec<_>>(),
                    }));
                    sets.push(set);
                }
            }
            let fin = |x: f64| if x.is_finite() { json!(x) } else { Value::Null };
            let lopt = llt::LltOptions { n_half: nh.max(20), ..Default::default() };
            let mut warm: Option<Vec<f64>> = None;
            let mut pts = Vec::new();
            for &al in &a.alphas {
                match a.method.as_str() {
                    "llt" => {
                        let r = llt::solve(&w, &sets, a.speed, nu, al, v.x_ref, &lopt, warm.as_deref());
                        if r.converged {
                            warm = Some(r.gamma.clone());
                        }
                        pts.push(json!({"alpha": al, "cl": r.cl, "cdi": r.cdi, "cdv": r.cdv, "cd": r.cd, "cm": r.cm, "speed": level_speed(r.cl),
                            "xcp": fin(if r.cl.abs() > 1e-9 { v.x_ref - r.cm * v.reference.mac / r.cl } else { f64::NAN }),
                            "e": fin(if r.cdi > 1e-12 { r.cl * r.cl / (std::f64::consts::PI * v.reference.aspect_ratio * r.cdi) } else { f64::NAN }),
                            "converged": r.converged, "clipped": r.clipped, "stalled": r.span_stalled.iter().filter(|&&q| q).count()}));
                    }
                    _ => {
                        let r = v.solve_ab(al, a.beta);
                        let mut p = json!({"alpha": al, "cl": r.cl, "cdi": r.cdi, "cm": r.cm, "e": fin(r.e), "converged": true,
                            "cy": r.cy, "cRoll": r.c_roll, "cn": r.cn, "xcp": fin(r.x_cp), "speed": level_speed(r.cl)});
                        if viscous {
                            let d = v.profile_drag(&w, &r, &sets, a.speed, nu);
                            p["cdv"] = json!(d.cdv);
                            p["cd"] = json!(r.cdi + d.cdv);
                            p["clipped"] = json!(d.clipped);
                            p["stalled"] = json!(d.span_stalled.iter().filter(|&&q| q).count());
                        }
                        pts.push(p);
                    }
                }
            }
            let sa = a.span_alpha.or(a.alphas.first().copied()).unwrap_or(0.0);
            let rs = v.solve_ab(sa, a.beta);
            let span = if a.method == "llt" {
                let r = llt::solve(&w, &sets, a.speed, nu, sa, v.x_ref, &lopt, None);
                json!({"alpha": sa, "y": r.span_y, "cl": r.span_cl, "clc": r.span_y.iter().zip(&r.span_cl).map(|(y, c)| c * w.station(*y).chord / v.reference.mac).collect::<Vec<_>>(),
                    "ai": r.span_ai_deg, "cd": r.span_cd, "clMax": r.span_cl_max, "stalled": r.span_stalled, "converged": r.converged, "re": r.span_re, "bending": r.span_bending})
            } else {
                let mut sp = json!({"alpha": sa, "y": rs.span_y, "cl": rs.span_cl, "clc": rs.span_clc, "ai": rs.span_ai_deg, "bending": rs.span_bending});
                if viscous {
                    let d = v.profile_drag(&w, &rs, &sets, a.speed, nu);
                    sp["cd"] = json!(d.span_cd);
                    sp["clMax"] = json!(d.span_cl_max);
                    sp["stalled"] = json!(d.span_stalled);
                    sp["re"] = json!(d.span_re);
                }
                sp
            };
            let r = v.reference;
            let m = &v.mesh;
            Ok(json!({
                "reference": {"area": r.area, "span": r.span, "mac": r.mac, "macXle": r.mac_x_le, "macY": r.mac_y, "aspectRatio": r.aspect_ratio, "sweepC4": r.sweep_c4_deg},
                "xRef": v.x_ref,
                "panels": v.panel_count(),
                "method": a.method,
                "mach": mach,
                "polars": polar_info,
                "warnings": warnings,
                "rho": rho,
                "mesh": {"nc": m.nc, "ns": m.ns, "pts": m.pts.clone()},
                "points": pts,
                "span": span,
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
        // Uçak: kanat + yatay kuyruk + dikey kuyruk
        let rect = |semi: f64, c: f64| json!([{"y": 0.0, "chord": c}, {"y": semi, "chord": c}]);
        let p = dispatch("plane_solve", json!({"surfaces": [
            {"kind": "wing", "sections": rect(1.0, 0.25)},
            {"kind": "htail", "sections": rect(0.3, 0.15), "x": 0.9, "z": 0.1, "incidence": -2.0},
            {"kind": "fin", "sections": rect(0.2, 0.15), "x": 0.9, "z": 0.1}],
            "xRef": 0.1, "alphas": [0.0, 4.0], "mass": 1.0, "nc": 8, "nHalf": 16})).unwrap();
        let st = &p["stability"];
        assert!(st["staticMargin"].as_f64().unwrap() > 0.05 && st["cnBeta"].as_f64().unwrap() > 0.0, "{st}");
        let t = &p["trim"];
        let at = t["alpha"].as_f64().unwrap();
        assert!(at > 0.0 && at < 10.0 && t["speed"].as_f64().unwrap() > 5.0, "{t}");
        assert_eq!(p["surfaces"].as_array().unwrap().len(), 3);
        let p = dispatch("plane_solve", json!({"surfaces": [
            {"kind": "wing", "sections": rect(1.0, 0.25)},
            {"kind": "htail", "sections": rect(0.3, 0.15), "x": 0.9, "z": 0.1},
            {"kind": "fin", "sections": rect(0.2, 0.15), "x": 0.9, "z": 0.1}],
            "controls": [{"kind": "elevator", "hinge": 0.7, "eta1": 1.0}, {"kind": "aileron", "hinge": 0.75, "eta0": 0.5, "eta1": 0.95}, {"kind": "rudder", "hinge": 0.6, "eta1": 1.0}],
            "xRef": 0.08, "alphas": [0.0, 4.0], "mass": 1.5, "speed": 13.0, "nc": 8, "nHalf": 14})).unwrap();
        assert!(p["level"]["elevator"].as_f64().unwrap() < 0.0, "{}", p["level"]);
        assert_eq!(p["controls"].as_array().unwrap().len(), 3);
        let names: Vec<_> = p["dynamics"]["longitudinal"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["short_period", "phugoid"], "{}", p["dynamics"]);
        assert!(p["dynamics"]["lateral"].as_array().unwrap().iter().any(|m| m["name"] == "dutch_roll"));
        assert!(dispatch("plane_solve", json!({"surfaces": [{"kind": "fin", "sections": rect(0.2, 0.15)}]})).is_err());
    }

    /// Montaj açısı büyük kuyruk: denge açısında Cm gerçekten sıfır
    /// (iki noktadan doğrusal kestirim α ≈ 25°'de Cm = −0.073 bırakıyordu)
    #[test]
    fn plane_trim_has_zero_moment() {
        let rect = |semi: f64, c: f64| json!([{"y": 0.0, "chord": c}, {"y": semi, "chord": c}]);
        let mut v = json!({"surfaces": [
            {"kind": "wing", "sections": rect(1.0, 0.25)},
            {"kind": "htail", "sections": rect(0.3, 0.15), "x": 0.9, "z": 0.1, "incidence": -12.0}],
            "fuselage": {"length": 1.2, "width": 0.1, "height": 0.1}, "xRef": 0.08, "nc": 6, "nHalf": 10});
        let p = dispatch("plane_solve", v.clone()).unwrap();
        let at = p["trim"]["alpha"].as_f64().unwrap();
        assert!(at > 10.0, "{at}");
        v["alphas"] = json!([at]);
        let cm = dispatch("plane_solve", v).unwrap()["points"][0]["cm"].as_f64().unwrap();
        assert!(cm.abs() < 1e-4, "α {at}: Cm {cm}");
    }

    /// Dengeli CL max: kuyruk aşağı yükü düşer; negatif Cl'de tutunma kaybeden
    /// kuyruk bildirilir; kestirilen eylemsizlik gövde boyunu kullanır.
    #[test]
    fn plane_trimmed_cl_max_and_tail_stall() {
        let w = |semi: f64, c: f64, a: &str| json!([{"y": 0.0, "chord": c, "airfoil": a}, {"y": semi, "chord": c, "airfoil": a}]);
        let mut v = json!({"surfaces": [
            {"kind": "wing", "sections": w(1.0, 0.25, "naca:0012"), "incidence": 1.0},
            {"kind": "htail", "sections": w(0.3, 0.25, "naca:0012"), "x": 0.9, "z": 0.2, "incidence": 0.0}],
            "fuselage": {"length": 2.0, "width": 0.1, "height": 0.1}, "viscous": true, "speed": 15.0, "mass": 1.5, "xRef": 0.08, "nc": 6, "nHalf": 10, "alphas": [0.0]});
        let free = dispatch("plane_solve", v.clone()).unwrap();
        v["controls"] = json!([{"kind": "elevator", "hinge": 0.6, "eta1": 1.0}]);
        let trimmed = dispatch("plane_solve", v.clone()).unwrap();
        let cl = |p: &Value| p["clMax"]["cl"].as_f64().unwrap();
        assert!(cl(&trimmed) < cl(&free) - 0.05, "{} {}", cl(&trimmed), cl(&free));
        let iyy = free["dynamics"]["inertia"]["iyy"].as_f64().unwrap();
        assert!((iyy - 1.5 * (2.0f64 * 0.38 / 2.0).powi(2)).abs() < 1e-9, "{iyy}");
        assert_eq!(trimmed["points"][0]["stalled"], 0);
        v["surfaces"][1]["incidence"] = json!(-20.0);
        v["alphas"] = json!([-4.0]);
        assert!(dispatch("plane_solve", v).unwrap()["points"][0]["stalled"].as_u64().unwrap() > 0);
    }

    /// panic = abort: bozuk girdi masaüstü uygulamasını kapatmamalı
    #[test]
    fn malformed_geometry_is_an_error() {
        for t in ["1e19 1e19\n", "A\n9223372036854775808 9223372036854775808\n0 0\n1 1\n", "A\n1e300 5\n"] {
            assert!(dispatch("load_dat", json!({"text": t})).is_err());
        }
        let line: Vec<f64> = (0..20).map(|i| i as f64 / 19.0).collect();
        let huge: Vec<f64> = (0..60).map(|i| 1e308 * (i as f64 * 0.1).cos()).collect();
        let huge_y: Vec<f64> = (0..60).map(|i| 1e307 * (i as f64 * 0.1).sin()).collect();
        for (x, y) in [(line, vec![0.0; 20]), (huge, huge_y)] {
            for c in ["export_dxf", "edit_airfoil", "inviscid", "viscous", "polar", "export_dat"] {
                let r = dispatch(c, json!({"name": "q", "x": x, "y": y, "chordMm": 100.0, "flapDeg": 10.0, "thicknessScale": 1.2, "alphas": [0.0], "re": 1e5}));
                assert!(r.is_err(), "{c}");
            }
        }
        let y0 = json!([{"y": 0.2, "chord": 0.3}, {"y": 1.0, "chord": 0.2}]);
        assert!(dispatch("wing_solve", json!({"sections": y0, "alphas": [3.0]})).unwrap_err().contains("RootNotAtZero"));
    }

    #[test]
    fn wing_viscous_methods() {
        let secs = json!([{"y": 0.0, "chord": 0.25, "airfoil": "naca:2412"}, {"y": 1.0, "chord": 0.25, "airfoil": "naca:2412"}]);
        for m in ["vlm_visc", "llt"] {
            let r = dispatch("wing_solve", json!({"sections": secs, "method": m, "speed": 20.0, "alphas": [2.0, 6.0], "nc": 8, "nHalf": 12})).unwrap();
            let p = &r["points"][1];
            assert!(p["converged"].as_bool().unwrap(), "{m}");
            let (cl, cd) = (p["cl"].as_f64().unwrap(), p["cd"].as_f64().unwrap());
            assert!(cl > 0.55 && cl < 0.8 && cd > 0.02 && cd < 0.04, "{m}: CL {cl} CD {cd}");
        }
        let e = dispatch("wing_solve", json!({"sections": [{"y": 0.0, "chord": 0.25}, {"y": 1.0, "chord": 0.25}], "method": "llt", "alphas": [2.0]}));
        assert!(e.is_err());
    }
}
