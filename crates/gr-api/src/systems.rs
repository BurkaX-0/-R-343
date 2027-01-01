//! İtki, multirotor, performans ve görev komutları.
use gr_core::atmosphere::isa_with_offset;
use gr_core::propulsion::copter::{Copter, Flight};
use gr_core::propulsion::electric::{Battery, Chemistry, Esc, Motor};
use gr_core::propulsion::mission::{fly, Phase, Vehicle};
use gr_core::propulsion::performance::{ceiling, gust_dn, sweep, takeoff, Aircraft, DragPolar, Power};
use gr_core::propulsion::prop::{number_rows, Air, Family, PropPoint, Propeller, Station};
use gr_core::propulsion::{Drive, Operating};
use serde::Deserialize;
use serde_json::{json, Value};

const INCH: f64 = 0.0254;

fn args<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("invalid arguments: {e}"))
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Calib {
    rpm: f64,
    /// [N]
    thrust: f64,
    /// Mil gücü [W]; 0 = bilinmiyor
    #[serde(default)]
    power: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PropArgs {
    /// [inç]
    diameter: f64,
    pitch: f64,
    blades: usize,
    /// Pala ailesi anahtarı (Family::key)
    family: String,
    #[serde(default = "one")]
    width: f64,
    #[serde(default)]
    calib: Option<Calib>,
    /// UIUC biçimli J CT CP metni
    #[serde(default)]
    table: String,
    /// r/R c/R β[°] satırları
    #[serde(default)]
    geometry: String,
}
fn one() -> f64 {
    1.0
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MotorArgs {
    kv: f64,
    /// [mΩ]
    rm: f64,
    i0: f64,
    v0: f64,
    i_max: f64,
    /// [g]
    mass: f64,
    #[serde(default = "one")]
    gear: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct BatteryArgs {
    /// "lipo" | "lihv" | "liion"
    chemistry: String,
    series: usize,
    parallel: usize,
    cell_ah: f64,
    c_rate: f64,
    /// Hücre iç direnci [mΩ]; boşsa kestirilir
    #[serde(default)]
    r_cell: Option<f64>,
    #[serde(default = "t25")]
    temp: f64,
}
fn t25() -> f64 {
    25.0
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DriveArgs {
    prop: PropArgs,
    motor: MotorArgs,
    esc_a: f64,
    /// ESC + kablo direnci [mΩ]; boşsa kestirilir
    #[serde(default)]
    esc_r: Option<f64>,
    count: usize,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct EnvArgs {
    #[serde(default)]
    altitude: f64,
    #[serde(default)]
    delta_t: f64,
    #[serde(default)]
    avionics: f64,
    #[serde(default = "fifth")]
    reserve: f64,
}
fn fifth() -> f64 {
    0.2
}

fn pos(v: f64, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(v)
    } else {
        Err(format!("{what} out of range ({lo}–{hi}): {v}"))
    }
}

fn air_at(alt: f64, dt: f64) -> Result<(Air, f64), String> {
    let s = isa_with_offset(alt, dt).map_err(|_| "altitude or temperature out of range".to_string())?;
    Ok((Air { rho: s.density, mu: s.dynamic_viscosity, a: s.speed_of_sound }, s.temperature - 273.15))
}

impl PropArgs {
    /// Aile içinde ölçülmüş bir boyut, değiştirilmeden kullanılıyor
    fn measured(&self) -> bool {
        self.width == 1.0
            && self.geometry.trim().is_empty()
            && Family::ALL.into_iter().any(|f| f.key() == self.family && Propeller::is_measured(f, self.diameter * INCH, self.pitch * INCH, self.blades))
    }
    fn build(&self, air: &Air) -> Result<Propeller, String> {
        let d = pos(self.diameter, 1.0, 200.0, "propeller diameter [in]")?;
        let p = pos(self.pitch, 0.1, 300.0, "propeller pitch [in]")?;
        if p / d > 2.0 {
            return Err("pitch/diameter must be at most 2".into());
        }
        if !(1..=8).contains(&self.blades) {
            return Err("blade count must be 1–8".into());
        }
        let fam = Family::ALL.into_iter().find(|f| f.key() == self.family).ok_or_else(|| format!("unknown propeller family: {}", self.family))?;
        let mut q = Propeller::generic("", d * INCH, p * INCH, self.blades, fam, pos(self.width, 0.3, 3.0, "blade width factor")?);
        if !self.geometry.trim().is_empty() {
            let mut st: Vec<Station> = number_rows(&self.geometry)
                .into_iter()
                .filter_map(|v| {
                    (v.len() >= 3 && v[0] > 0.0 && v[0] <= 1.0 && v[1] > 0.0 && v[1] < 1.0 && v[2].abs() < 90.0).then(|| Station { r: v[0], c: v[1], beta: v[2] })
                })
                .collect();
            st.sort_by(|a, b| a.r.total_cmp(&b.r));
            st.dedup_by(|a, b| (a.r - b.r).abs() < 1e-6);
            if st.len() < 3 {
                return Err("blade geometry needs at least 3 rows: r/R  c/R  beta°".into());
            }
            q.stations = st;
        }
        if !self.table.trim().is_empty() {
            q.table = Some(Propeller::parse_table(&self.table).ok_or("performance table needs at least 3 rows at one rpm: J  CT  CP")?);
        } else if let Some(c) = &self.calib {
            pos(c.rpm, 100.0, 1e5, "calibration rpm")?;
            pos(c.thrust, 1e-3, 1e4, "calibration thrust")?;
            pos(c.power, 0.0, 1e6, "calibration power")?;
            q.calibrate(c.rpm, c.thrust, c.power, air).ok_or("the static test point cannot be reproduced by this blade; check rpm, thrust, power and size")?;
        }
        Ok(q)
    }
}

impl DriveArgs {
    fn build(&self, air: &Air) -> Result<Drive, String> {
        let m = &self.motor;
        if !(1..=32).contains(&self.count) {
            return Err("motor count must be 1–32".into());
        }
        let ia = pos(self.esc_a, 1.0, 2000.0, "ESC current [A]")?;
        let mut esc = Esc::typical(ia);
        if let Some(r) = self.esc_r {
            esc.r = pos(r, 0.0, 1000.0, "ESC resistance [mΩ]")? * 1e-3;
        }
        Ok(Drive {
            motor: Motor {
                name: String::new(),
                kv: pos(m.kv, 5.0, 50000.0, "motor Kv")?,
                rm: pos(m.rm, 0.1, 10000.0, "motor resistance [mΩ]")? * 1e-3,
                i0: pos(m.i0, 0.0, 100.0, "no-load current [A]")?,
                v0: pos(m.v0, 0.5, 200.0, "no-load voltage [V]")?,
                i_max: pos(m.i_max, 0.0, 5000.0, "motor current limit [A]")?,
                p_max: 0.0,
                mass: pos(m.mass, 1.0, 50000.0, "motor mass [g]")? * 1e-3,
            },
            esc,
            prop: self.prop.build(air)?,
            count: self.count,
            gear: pos(m.gear, 0.1, 50.0, "gear ratio")?,
        })
    }
}

impl BatteryArgs {
    fn build(&self) -> Result<Battery, String> {
        let chemistry = match self.chemistry.as_str() {
            "lipo" => Chemistry::LiPo,
            "lihv" => Chemistry::LiHv,
            "liion" => Chemistry::LiIon,
            c => return Err(format!("unknown battery chemistry: {c}")),
        };
        if !(1..=60).contains(&self.series) || !(1..=100).contains(&self.parallel) {
            return Err("cells in series must be 1–60, in parallel 1–100".into());
        }
        let ah = pos(self.cell_ah, 0.05, 500.0, "cell capacity [Ah]")?;
        let c = pos(self.c_rate, 0.2, 300.0, "discharge rating [C]")?;
        let r = match self.r_cell {
            Some(r) => pos(r, 0.01, 1000.0, "cell resistance [mΩ]")? * 1e-3,
            None => Battery::typical_r(chemistry, ah, c),
        };
        Ok(Battery { chemistry, series: self.series, parallel: self.parallel, cell_ah: ah, c_rate: c, r_cell: r, mass: 0.0, temp_c: pos(self.temp, -30.0, 70.0, "battery temperature")? })
    }
}

fn num(v: f64) -> Value {
    if v.is_finite() { json!(v) } else { Value::Null }
}

fn prop_json(p: &PropPoint) -> Value {
    json!({"thrust": p.thrust, "torque": p.torque, "power": p.power, "ct": p.ct, "cp": p.cp, "j": p.j, "eta": p.eta, "re75": p.re75, "tipMach": p.tip_mach, "stalled": p.stalled})
}

fn op_json(o: &Operating, temp: f64, n: usize, avionics: f64) -> Value {
    json!({
        "rpm": o.rpm, "throttle": o.throttle, "thrust": o.prop.thrust, "thrustTotal": o.prop.thrust * n as f64, "prop": prop_json(&o.prop),
        "iMotor": o.motor.current, "vMotor": o.motor.volts, "pElec": o.motor.p_elec, "pShaft": o.motor.p_shaft, "etaMotor": o.motor.eta,
        "escLoss": o.esc_loss, "pBattTotal": o.p_batt * n as f64 + avionics, "iBatt": o.i_batt_total, "vBatt": o.v_batt, "motorTemp": temp,
        "gPerW": if o.p_batt > 0.0 { json!(o.prop.thrust / 0.00980665 / o.p_batt) } else { Value::Null },
    })
}

/// Tam gaz ve sürekli çalışma sınırlarına göre uyarı anahtarları
fn limits(o: &Operating, temp: f64, d: &Drive, b: &Battery) -> Vec<&'static str> {
    let mut w = vec![];
    let mut band = |v: f64, amber: f64, red: f64, a: &'static str, r: &'static str| {
        if v > red { w.push(r) } else if v > amber { w.push(a) }
    };
    if d.motor.i_max > 0.0 {
        band(o.motor.current / d.motor.i_max, 0.9, 1.0, "motor_near", "motor_over");
    }
    band(o.motor.current / d.esc.i_max, 0.8, 1.0, "esc_near", "esc_over");
    band(o.i_batt_total / b.i_max(), 0.7, 1.0, "battery_near", "battery_over");
    band(temp, 80.0, 100.0, "temp_near", "temp_over");
    band(o.prop.tip_mach, 0.6, 0.8, "tip_near", "tip_over");
    if o.v_batt < b.cutoff_cell() * b.series as f64 {
        w.push("voltage_low");
    }
    w
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PropCmd {
    prop: PropArgs,
    rpms: Vec<f64>,
    #[serde(default)]
    altitude: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrainCmd {
    drive: DriveArgs,
    battery: BatteryArgs,
    env: EnvArgs,
    /// Uçuş hızı [m/s]
    #[serde(default)]
    speed: f64,
    /// İtki–hız eğrisi üst sınırı
    #[serde(default = "v40")]
    v_max: f64,
}
fn v40() -> f64 {
    40.0
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CopterArgs {
    drive: DriveArgs,
    battery: BatteryArgs,
    env: EnvArgs,
    mass: f64,
    #[serde(default)]
    coaxial: bool,
    #[serde(default = "quarter")]
    spacing: f64,
    cda: f64,
}
fn quarter() -> f64 {
    0.25
}

impl CopterArgs {
    fn build(&self, air: &Air, amb: f64) -> Result<Copter, String> {
        if self.coaxial && self.drive.count % 2 != 0 {
            return Err("a coaxial layout needs an even rotor count".into());
        }
        Ok(Copter {
            drive: self.drive.build(air)?,
            battery: self.battery.build()?,
            mass: pos(self.mass, 0.01, 5000.0, "take-off mass [kg]")?,
            coaxial: if self.coaxial { Some(pos(self.spacing, 0.01, 5.0, "rotor spacing/diameter")?) } else { None },
            cda: pos(self.cda, 0.0, 50.0, "drag area [m²]")?,
            avionics_w: pos(self.env.avionics, 0.0, 1e5, "avionics power [W]")?,
            reserve: pos(self.env.reserve, 0.0, 0.9, "battery reserve")?,
            ambient_c: amb,
        })
    }
}

fn flight_json(f: &Flight, n: usize, av: f64) -> Value {
    json!({"v": f.v, "tilt": f.tilt_deg, "power": f.power, "time": num(f.time_s), "range": num(f.range_m), "cutoff": f.cutoff, "op": op_json(&f.op, f.motor_temp, n, av)})
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AircraftArgs {
    mass: f64,
    area: f64,
    span: f64,
    cl_max: f64,
    #[serde(default)]
    cda_extra: f64,
    /// (CL, CD) noktaları; boşsa cd0 ve e kullanılır
    #[serde(default)]
    polar: Vec<(f64, f64)>,
    #[serde(default)]
    cd0: f64,
    #[serde(default = "e08")]
    e: f64,
    #[serde(default = "cla0")]
    cl_alpha: f64,
}
fn e08() -> f64 {
    0.8
}
fn cla0() -> f64 {
    4.8
}

impl AircraftArgs {
    fn build(&self) -> Result<Aircraft, String> {
        let area = pos(self.area, 1e-3, 1e4, "wing area [m²]")?;
        let span = pos(self.span, 0.01, 500.0, "wing span [m]")?;
        let polar = if self.polar.is_empty() {
            DragPolar::Parabolic { cd0: pos(self.cd0, 1e-4, 1.0, "CD0")?, k: 1.0 / (std::f64::consts::PI * span * span / area * pos(self.e, 0.1, 1.5, "span efficiency e")?) }
        } else {
            let mut t: Vec<(f64, f64)> = self.polar.iter().copied().filter(|p| p.0.is_finite() && p.1.is_finite() && p.1 > 0.0).collect();
            t.sort_by(|a, b| a.0.total_cmp(&b.0));
            t.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
            if t.len() < 3 {
                return Err("drag polar needs at least 3 valid points".into());
            }
            // Tutunma kaybı sonrası noktalar CL'ye göre sıralanınca eğriye karışır:
            // daha büyük CL'de daha az sürükleme varsa nokta atılır
            let i0 = (0..t.len()).min_by(|&a, &b| t[a].1.total_cmp(&t[b].1)).unwrap_or(0);
            let mut keep = vec![true; t.len()];
            let mut m = f64::INFINITY;
            for i in (i0..t.len()).rev() {
                keep[i] = t[i].1 <= m;
                m = m.min(t[i].1);
            }
            m = f64::INFINITY;
            for i in 0..i0 {
                keep[i] = t[i].1 <= m;
                m = m.min(t[i].1);
            }
            let mut k = keep.iter();
            t.retain(|_| *k.next().unwrap_or(&true));
            if t.len() < 3 {
                return Err("drag polar needs at least 3 valid points before stall".into());
            }
            DragPolar::Table(t)
        };
        Ok(Aircraft { mass: pos(self.mass, 0.01, 5000.0, "take-off mass [kg]")?, area, polar, cl_max: pos(self.cl_max, 0.1, 5.0, "CL max")?, cda_extra: pos(self.cda_extra, 0.0, 50.0, "drag area [m²]")? })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PerfCmd {
    aircraft: AircraftArgs,
    drive: DriveArgs,
    battery: BatteryArgs,
    env: EnvArgs,
    #[serde(default = "mu0")]
    mu: f64,
    #[serde(default = "cl04")]
    cl_ground: f64,
    #[serde(default)]
    headwind: f64,
    /// Elle atış hızı [m/s]
    #[serde(default)]
    hand_launch: f64,
    #[serde(default = "n38")]
    n_pos: f64,
    #[serde(default = "n15")]
    n_neg: f64,
    #[serde(default = "gust")]
    gust: f64,
    #[serde(default = "bank")]
    bank: f64,
}
fn mu0() -> f64 {
    0.04
}
fn cl04() -> f64 {
    0.4
}
fn n38() -> f64 {
    3.8
}
fn n15() -> f64 {
    1.5
}
fn gust() -> f64 {
    7.62
}
fn bank() -> f64 {
    45.0
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhaseArgs {
    kind: String,
    /// [s] / [m/s] / [m]
    #[serde(default)]
    time: f64,
    #[serde(default)]
    speed: f64,
    #[serde(default)]
    rate: f64,
    #[serde(default)]
    height: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MissionCmd {
    aircraft: AircraftArgs,
    drive: DriveArgs,
    battery: BatteryArgs,
    env: EnvArgs,
    #[serde(default)]
    lift: Option<CopterArgs>,
    #[serde(default)]
    lift_cda: f64,
    phases: Vec<PhaseArgs>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SuggestCmd {
    copter: CopterArgs,
    d_min: f64,
    d_max: f64,
    #[serde(default = "two")]
    tw_min: f64,
}
fn two() -> f64 {
    2.0
}

pub fn dispatch(cmd: &str, input: Value) -> Result<Value, String> {
    match cmd {
        "prop" => {
            let a: PropCmd = args(input)?;
            let (air, _) = air_at(a.altitude, 0.0)?;
            let p = a.prop.build(&air)?;
            if a.rpms.is_empty() || a.rpms.len() > 6 {
                return Err("1 to 6 rpm values".into());
            }
            let mut curves = vec![];
            for &rpm in &a.rpms {
                pos(rpm, 100.0, 1e5, "rpm")?;
                let mut pts = vec![];
                // Sıfır itkiye dek J taraması; ölçüm tablosunun sonundan öteye gidilmez
                let j_end = p.table.as_ref().and_then(|t| t.last()).map_or(3.0, |r| r[0]);
                for k in 0..=100 {
                    let j = (0.03 * k as f64).min(j_end);
                    let r = p.solve(j * rpm / 60.0 * p.diameter, rpm, &air);
                    pts.push(prop_json(&r));
                    if r.ct < 0.0 || j >= j_end {
                        break;
                    }
                }
                curves.push(json!({"rpm": rpm, "points": pts}));
            }
            let geo: Vec<Value> = p.stations.iter().map(|s| json!([s.r, s.c, s.beta])).collect();
            Ok(json!({"curves": curves, "geometry": geo, "source": if p.table.is_some() { "table" } else if a.prop.calib.is_some() { "calibrated" } else if a.prop.measured() { "measured" } else if a.prop.geometry.trim().is_empty() { "generic" } else { "geometry" }, "rho": air.rho}))
        }
        "powertrain" => {
            let a: TrainCmd = args(input)?;
            let (air, amb) = air_at(a.env.altitude, a.env.delta_t)?;
            let (d, b) = (a.drive.build(&air)?, a.battery.build()?);
            let v = pos(a.speed, 0.0, 200.0, "speed")?;
            let av = pos(a.env.avionics, 0.0, 1e5, "avionics power [W]")?;
            let soc = 0.5 * (1.0 + pos(a.env.reserve, 0.0, 0.9, "battery reserve")?);
            let at = |v: f64, th: f64, s: f64| d.with_heat(v, amb, &air, |t| d.at_throttle(v, th, &air, &b, s, t, av));
            let table: Vec<Value> = (2..=20).filter_map(|k| at(v, 0.05 * k as f64, soc).map(|(o, t)| op_json(&o, t, d.count, av))).collect();
            let (full, tf) = at(v, 1.0, 1.0).ok_or("the battery cannot supply this motor and propeller at full throttle")?;
            let vm = pos(a.v_max, 1.0, 200.0, "speed range")?;
            let speeds: Vec<Value> = (0..=20)
                .filter_map(|k| {
                    let v = vm * k as f64 / 20.0;
                    at(v, 1.0, soc).map(|(o, _)| json!({"v": v, "thrust": o.prop.thrust * d.count as f64, "eta": o.prop.eta, "power": o.p_batt * d.count as f64 + av, "rpm": o.rpm, "etaTotal": if o.prop.thrust > 0.0 { o.prop.thrust * v / o.p_batt } else { 0.0 }}))
                })
                .collect();
            let (t_full, _, _) = b.endurance(full.p_batt * d.count as f64 + av, 1.0, a.env.reserve);
            Ok(json!({"full": op_json(&full, tf, d.count, av), "table": table, "speeds": speeds, "warnings": limits(&full, tf, &d, &b),
                "battery": battery_json(&b), "escR": d.esc.r * 1e3, "timeFull": num(t_full), "rho": air.rho, "ambient": amb}))
        }
        "copter" => {
            let a: CopterArgs = args(input)?;
            let (air, amb) = air_at(a.env.altitude, a.env.delta_t)?;
            let c = a.build(&air, amb)?;
            copter_json(&c, &air)
        }
        "suggest" => {
            let a: SuggestCmd = args(input)?;
            let (air, amb) = air_at(a.copter.env.altitude, a.copter.env.delta_t)?;
            let base = a.copter.build(&air, amb)?;
            let (lo, hi) = (pos(a.d_min, 2.0, 60.0, "diameter")?, pos(a.d_max, 2.0, 60.0, "diameter")?);
            if hi < lo {
                return Err("largest diameter is below the smallest".into());
            }
            pos(a.tw_min, 0.0, 20.0, "minimum thrust/weight")?;
            let n = (((hi - lo).round() as usize) + 1).min(16);
            let mut out = vec![];
            for i in 0..n {
                let dia = if n > 1 { lo + (hi - lo) * i as f64 / (n - 1) as f64 } else { lo };
                for pr in [0.35, 0.45, 0.55, 0.7] {
                    for k in [0.5, 0.63, 0.8, 1.0, 1.25, 1.6] {
                        let mut c = base.clone();
                        let q = &a.copter.drive.prop;
                        let g = PropArgs { diameter: dia, pitch: (dia * pr * 2.0).round() / 2.0, calib: None, table: String::new(), geometry: String::new(), ..q.clone() };
                        c.drive.prop = g.build(&air)?;
                        // Aynı motor kütlesinde sarım değişimi: Rm, I0 ∝ Kv² ve Kv
                        c.drive.motor.kv *= k;
                        c.drive.motor.rm /= k * k;
                        c.drive.motor.i0 *= k;
                        let Some((full, tf, th)) = c.full_throttle(&air, 1.0) else { continue };
                        let tw = th / (c.mass * 9.80665);
                        let w = limits(&full, tf, &c.drive, &c.battery);
                        if tw < a.tw_min || w.iter().any(|w| w.ends_with("over")) {
                            continue;
                        }
                        if let Some(f) = c.flight(0.0, &air) {
                            out.push((f.time_s, json!({"diameter": g.diameter, "pitch": g.pitch, "kv": c.drive.motor.kv, "tw": tw, "time": f.time_s, "throttle": f.op.throttle, "current": full.motor.current, "warnings": w})));
                        }
                    }
                }
            }
            out.sort_by(|a, b| b.0.total_cmp(&a.0));
            Ok(json!({"items": out.into_iter().take(12).map(|o| o.1).collect::<Vec<_>>()}))
        }
        "performance" => {
            let a: PerfCmd = args(input)?;
            let (air, amb) = air_at(a.env.altitude, a.env.delta_t)?;
            let ac = a.aircraft.build()?;
            let pw = Power { drive: a.drive.build(&air)?, battery: a.battery.build()?, avionics_w: pos(a.env.avionics, 0.0, 1e5, "avionics power [W]")?, reserve: pos(a.env.reserve, 0.0, 0.9, "battery reserve")?, ambient_c: amb };
            let n = pw.drive.count;
            let (pts, s) = sweep(&ac, &pw, &air, 32);
            let w = ac.mass * 9.80665;
            let points: Vec<Value> = pts
                .iter()
                .map(|p| {
                    json!({"v": p.v, "cl": p.cl, "drag": p.drag, "tMax": p.t_max, "climb": p.climb, "power": num(p.power), "time": num(p.time_s), "range": num(p.range_m), "ld": w / p.drag,
                        "throttle": p.cruise.map(|c| c.0.throttle), "rpm": p.cruise.map(|c| c.0.rpm), "etaProp": p.cruise.map(|c| c.0.prop.eta), "etaMotor": p.cruise.map(|c| c.0.motor.eta)})
                })
                .collect();
            pos(a.mu, 0.0, 1.0, "rolling friction")?;
            pos(a.cl_ground, 0.0, 5.0, "ground CL")?;
            pos(a.hand_launch, 0.0, 200.0, "hand launch speed")?;
            pos(a.gust, 0.0, 50.0, "gust speed")?;
            pos(a.aircraft.cl_alpha, 0.1, 10.0, "lift slope [1/rad]")?;
            // Kalkış itkisi: kaba hız tablosu, ara değerle
            let vl = 1.2 * s.v_stall;
            let tt: Vec<f64> = (0..=12).map(|k| pw.thrust(vl * k as f64 / 12.0, &air, 0.95)).collect();
            let th = |v: f64| {
                let x = (v / vl * 12.0).clamp(0.0, 12.0);
                let i = (x as usize).min(11);
                tt[i] + (x - i as f64) * (tt[i + 1] - tt[i])
            };
            let to = takeoff(&ac, th, air.rho, a.mu, a.cl_ground, pos(a.headwind, 0.0, 30.0, "headwind")?);
            let hand = if a.hand_launch > 0.0 {
                let v = a.hand_launch;
                let d = ac.level(v.max(s.v_stall), air.rho).1;
                json!({"ok": v >= 1.1 * s.v_stall && th(v.min(vl)) > d, "vNeeded": 1.1 * s.v_stall, "excess": th(v.min(vl)) - d})
            } else {
                Value::Null
            };
            let ceil = ceiling(&ac, &pw, |h| air_at(h, a.env.delta_t).ok().map(|q| q.0), 0.5);
            // V–n
            let (np, nn) = (pos(a.n_pos, 1.0, 20.0, "positive load factor")?, pos(a.n_neg, 0.0, 20.0, "negative load factor")?);
            let mac = ac.area / a.aircraft.span;
            let vc = s.best_range.map_or(1.5 * s.v_stall, |b| b.0).max(s.v_stall * 1.2);
            let vmax = s.v_max.unwrap_or(2.0 * s.v_stall);
            let vd = 1.2 * vmax.max(vc);
            let dn = gust_dn(&ac, a.aircraft.cl_alpha, mac, air.rho, vc, a.gust);
            let nb = 1.0 / pos(a.bank, 1.0, 85.0, "bank angle")?.to_radians().cos();
            let v_turn = (1.2 * s.v_stall * nb.sqrt()).max(vc);
            let (rad, rate, _) = gr_core::propulsion::performance::turn(v_turn, a.bank);
            let (full, tf) = pw.full(0.0, &air, 1.0).ok_or("the battery cannot supply this motor and propeller at full throttle")?;
            let pair = |o: Option<(f64, f64)>| o.map(|q| json!({"v": q.0, "value": q.1}));
            let mut warn = limits(&full, tf, &pw.drive, &pw.battery);
            if s.v_max.is_none() {
                warn.push("no_level_flight");
            }
            Ok(json!({
                "points": points, "vStall": s.v_stall, "vMax": s.v_max, "vMin": s.v_min, "bestClimb": pair(s.best_climb), "bestTime": pair(s.best_time), "bestRange": pair(s.best_range),
                "ldMax": {"v": s.ld_max.0, "value": s.ld_max.1}, "staticThrust": full.prop.thrust * n as f64, "tw": full.prop.thrust * n as f64 / w,
                "takeoff": to.map(|t| json!({"distance": t.distance, "time": t.time, "v": t.v_lof})), "handLaunch": hand, "ceiling": ceil,
                "vn": {"vs": s.v_stall, "va": s.v_stall * np.sqrt(), "vc": vc, "vd": vd, "nPos": np, "nNeg": nn, "gust": dn},
                "turn": {"v": v_turn, "radius": rad, "rate": rate, "n": nb},
                "full": op_json(&full, tf, n, pw.avionics_w), "warnings": warn, "battery": battery_json(&pw.battery), "rho": air.rho, "wingLoading": ac.mass / ac.area,
            }))
        }
        "mission" => {
            let a: MissionCmd = args(input)?;
            let (air, amb) = air_at(a.env.altitude, a.env.delta_t)?;
            let ac = a.aircraft.build()?;
            let bat = a.battery.build()?;
            let pw = Power { drive: a.drive.build(&air)?, battery: bat.clone(), avionics_w: pos(a.env.avionics, 0.0, 1e5, "avionics power [W]")?, reserve: pos(a.env.reserve, 0.0, 0.9, "battery reserve")?, ambient_c: amb };
            let lift = match &a.lift {
                // Ortak batarya: kaldırma sistemi görev bataryasını kullanır
                Some(l) => Some(CopterArgs { battery: a.battery.clone(), env: a.env.clone(), mass: a.aircraft.mass, ..l.clone() }.build(&air, amb)?),
                None => None,
            };
            if a.phases.is_empty() || a.phases.len() > 60 {
                return Err("1 to 60 mission phases".into());
            }
            let mut ph = vec![];
            for p in &a.phases {
                let t = |v: f64| pos(v, 0.1, 1e6, "phase time [s]");
                let v = |v: f64| pos(v, 0.5, 200.0, "phase speed [m/s]");
                ph.push(match p.kind.as_str() {
                    "hover" => Phase::Hover { time: t(p.time)?, climb: 0.0 },
                    "vclimb" => {
                        let r = pos(p.rate, 0.1, 30.0, "vertical speed [m/s]")?;
                        Phase::Hover { time: pos(p.height, 0.1, 5000.0, "height [m]")? / r, climb: r }
                    }
                    "vdescent" => {
                        let r = pos(p.rate, 0.1, 30.0, "vertical speed [m/s]")?;
                        Phase::Hover { time: pos(p.height, 0.1, 5000.0, "height [m]")? / r, climb: -r }
                    }
                    "transition" => Phase::TransitionOut,
                    "back" => Phase::TransitionBack,
                    "cruise" => Phase::Cruise { v: v(p.speed)?, time: t(p.time)? },
                    "climb" | "descent" => {
                        let r = pos(p.rate, 0.05, 50.0, "vertical speed [m/s]")?;
                        if r >= p.speed {
                            return Err("climb rate must be below the flight speed".into());
                        }
                        Phase::Climb { v: v(p.speed)?, rate: if p.kind == "climb" { r } else { -r }, height: pos(p.height, 0.1, 10000.0, "height [m]")? }
                    }
                    "idle" => Phase::Idle { time: t(p.time)? },
                    k => return Err(format!("unknown mission phase: {k}")),
                });
            }
            let veh = Vehicle { ac: &ac, fwd: &pw, lift: lift.as_ref(), lift_cda: pos(a.lift_cda, 0.0, 10.0, "stopped rotor drag area")? };
            // Yer seviyesinin altına inen görevde en düşük geçerli irtifa kullanılır
            let air_h = |h: f64| air_at(a.env.altitude + h, a.env.delta_t).map_or(air, |q| q.0);
            let r = fly(&veh, &bat, &ph, &air_h, 1.0);
            let ok = r.len() == ph.len() && r.iter().all(|p| p.status == "ok");
            let end = r.last().map_or(1.0, |p| p.soc_end);
            // Yedek: görev sonunda kalan enerjiyle askı/seyir süresi
            let reserve = if ok && end > 0.0 {
                let one = |ph: Phase| fly(&veh, &bat, &[ph], &air_h, end).first().map(|p| p.time);
                json!({"hover": lift.as_ref().and_then(|_| one(Phase::Hover { time: 36000.0, climb: 0.0 })), "cruise": a.phases.iter().rev().find(|p| p.kind == "cruise").and_then(|p| one(Phase::Cruise { v: p.speed, time: 360000.0 }))})
            } else {
                Value::Null
            };
            let mut warn: Vec<&str> = vec![];
            if ok && end < a.env.reserve {
                warn.push("below_reserve");
            }
            if let Some(c) = &lift {
                if let Some((_, _, t)) = c.full_throttle(&air, 0.9) {
                    if t / (c.mass * 9.80665) < 1.5 {
                        warn.push("lift_tw_low");
                    }
                }
            }
            if r.iter().any(|p| p.i_max > bat.i_max()) {
                warn.push("battery_over");
            }
            Ok(json!({
                "phases": r.iter().map(|p| json!({"time": p.time, "distance": p.distance, "energy": p.energy_wh, "power": p.power, "powerMax": p.power_max, "socEnd": p.soc_end, "vMin": num(p.v_batt_min), "iMax": p.i_max, "status": p.status})).collect::<Vec<_>>(),
                "ok": ok, "time": r.iter().map(|p| p.time).sum::<f64>(), "distance": r.iter().map(|p| p.distance).sum::<f64>(), "energy": r.iter().map(|p| p.energy_wh).sum::<f64>(),
                "socEnd": end, "reserveTimes": reserve, "vStall": ac.v_stall(air.rho), "vTransition": 1.2 * ac.v_stall(air.rho), "warnings": warn, "battery": battery_json(&bat),
            }))
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}

fn battery_json(b: &Battery) -> Value {
    json!({"energy": b.energy_wh(), "usable": b.energy_wh() * b.energy_factor(), "capacity": b.capacity(), "resistance": b.resistance() * 1e3, "rCell": b.r_cell * 1e3, "vFull": b.ocv(1.0), "iMax": b.i_max(),
        "ocv": (0..=20).map(|k| json!([k as f64 / 20.0, b.ocv(k as f64 / 20.0)])).collect::<Vec<_>>()})
}

fn copter_json(c: &Copter, air: &Air) -> Result<Value, String> {
    let n = c.drive.count;
    let av = c.avionics_w;
    let w = c.mass * 9.80665;
    let (full, tf, t_full) = c.full_throttle(air, 1.0).ok_or("the battery cannot supply these motors at full throttle")?;
    let hover = c.flight(0.0, air);
    let mut warn = limits(&full, tf, &c.drive, &c.battery);
    let tw = t_full / w;
    if tw < 1.5 {
        warn.push("tw_low");
    } else if tw < 2.0 {
        warn.push("tw_marginal");
    }
    if hover.is_none() {
        warn.push("cannot_hover");
    }
    if let Some(h) = &hover {
        if h.op.throttle > 0.7 {
            warn.push("throttle_high");
        } else if h.op.throttle > 0.6 {
            warn.push("throttle_marginal");
        }
        if h.motor_temp > 80.0 {
            warn.push("hover_hot");
        }
        if h.cutoff {
            warn.push("cutoff_early");
        }
    }
    // İleri uçuş: %90 gaz itkisiyle taşınabilen eğim sınırı
    let mut pts: Vec<Flight> = vec![];
    if hover.is_some() {
        let mut v = 0.0;
        while v <= 60.0 {
            match c.flight(v, air) {
                Some(f) if f.op.throttle <= 0.9 && f.tilt_deg < 60.0 => pts.push(f),
                _ => break,
            }
            v += 1.0;
        }
    }
    let best = |f: &dyn Fn(&Flight) -> f64| pts.iter().max_by(|a, b| f(a).total_cmp(&f(b))).map(|p| flight_json(p, n, av));
    let table: Vec<Value> = c.throttle_table(air, 0.5 * (1.0 + c.reserve)).iter().map(|(_, o, t)| op_json(o, *t, n, av)).collect();
    Ok(json!({
        "hover": hover.as_ref().map(|h| flight_json(h, n, av)), "full": op_json(&full, tf, n, av), "tw": tw, "warnings": warn,
        "payload": (t_full / 2.0 / 9.80665 - c.mass),
        "diskLoading": w / (c.disk_area() * n as f64) / 9.80665 * if c.coaxial.is_some() { 2.0 } else { 1.0 },
        "forward": pts.iter().map(|p| flight_json(p, n, av)).collect::<Vec<_>>(),
        "bestTime": best(&|p| p.time_s), "bestRange": best(&|p| p.range_m), "maxSpeed": pts.last().filter(|_| pts.len() > 1).map(|p| p.v),
        "table": table, "battery": battery_json(&c.battery), "escR": c.drive.esc.r * 1e3, "rho": air.rho, "ambient": c.ambient_c,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(n: usize, d: f64, p: f64, kv: f64, fam: &str) -> Value {
        json!({"prop": {"diameter": d, "pitch": p, "blades": 2, "family": fam}, "motor": {"kv": kv, "rm": 80.0, "i0": 0.7, "v0": 10.0, "iMax": 35.0, "mass": 90.0}, "escA": 40.0, "count": n})
    }
    fn bat(s: usize, ah: f64) -> Value {
        json!({"chemistry": "lipo", "series": s, "parallel": 1, "cellAh": ah, "cRate": 45.0})
    }

    #[test]
    fn copter_and_suggest() {
        let env = json!({"avionics": 5.0, "reserve": 0.2});
        let c = json!({"drive": drive(4, 10.0, 4.5, 900.0, "slowfly"), "battery": bat(4, 5.0), "env": env, "mass": 1.8, "cda": 0.02});
        let r = dispatch("copter", c.clone()).unwrap();
        let t = r["hover"]["time"].as_f64().unwrap() / 60.0;
        assert!(t > 8.0 && t < 30.0, "{t}");
        assert!(r["tw"].as_f64().unwrap() > 1.5 && r["bestRange"]["v"].as_f64().unwrap() >= r["bestTime"]["v"].as_f64().unwrap());
        let s = dispatch("suggest", json!({"copter": c, "dMin": 9.0, "dMax": 12.0})).unwrap();
        assert!(!s["items"].as_array().unwrap().is_empty());
        let mut odd = json!({"drive": drive(3, 10.0, 4.5, 900.0, "slowfly"), "battery": bat(4, 5.0), "env": env, "mass": 1.8, "cda": 0.02});
        odd["coaxial"] = json!(true);
        assert!(dispatch("copter", odd).is_err());
    }

    #[test]
    fn fixed_wing_performance_and_mission() {
        let env = json!({"avionics": 5.0, "reserve": 0.2});
        let ac = json!({"mass": 2.0, "area": 0.4, "span": 1.7, "clMax": 1.2, "cd0": 0.035, "e": 0.8});
        let p = dispatch("performance", json!({"aircraft": ac, "drive": drive(1, 10.0, 6.0, 1000.0, "electric"), "battery": bat(3, 4.0), "env": env, "handLaunch": 9.5})).unwrap();
        assert!(p["vMax"].as_f64().unwrap() > p["vStall"].as_f64().unwrap() * 1.5, "{p}");
        assert!(p["takeoff"]["distance"].as_f64().unwrap() > 1.0 && p["handLaunch"]["ok"] == true, "{}", p["handLaunch"]);
        let m = dispatch("mission", json!({"aircraft": ac, "drive": drive(1, 10.0, 6.0, 1000.0, "electric"), "battery": bat(3, 4.0), "env": env,
            "phases": [{"kind": "climb", "speed": 12.0, "rate": 2.0, "height": 100.0}, {"kind": "cruise", "speed": 14.0, "time": 600.0}, {"kind": "descent", "speed": 13.0, "rate": 1.0, "height": 100.0}]})).unwrap();
        assert_eq!(m["ok"], true, "{m}");
        assert!(m["phases"][0]["power"].as_f64().unwrap() > m["phases"][1]["power"].as_f64().unwrap());
        assert!(dispatch("mission", json!({"aircraft": ac, "drive": drive(1, 10.0, 6.0, 1000.0, "electric"), "battery": bat(3, 4.0), "env": env, "phases": []})).is_err());
    }

    #[test]
    fn prop_and_powertrain() {
        let r = dispatch("prop", json!({"prop": {"diameter": 10.0, "pitch": 5.0, "blades": 2, "family": "electric", "calib": {"rpm": 6000.0, "thrust": 5.0, "power": 50.0}}, "rpms": [6000.0]})).unwrap();
        assert_eq!(r["source"], "calibrated");
        assert!((r["curves"][0]["points"][0]["thrust"].as_f64().unwrap() - 5.0).abs() < 1e-3);
        let r = dispatch("powertrain", json!({"drive": drive(1, 10.0, 5.0, 900.0, "electric"), "battery": bat(3, 3.0), "env": {}})).unwrap();
        assert!(r["full"]["thrust"].as_f64().unwrap() > 3.0);
        for bad in [json!({"diameter": -1.0, "pitch": 5.0, "blades": 2, "family": "electric"}), json!({"diameter": 10.0, "pitch": 5.0, "blades": 0, "family": "electric"}), json!({"diameter": 10.0, "pitch": 5.0, "blades": 2, "family": "x"})] {
            assert!(dispatch("prop", json!({"prop": bad, "rpms": [5000.0]})).is_err());
        }
    }

    fn perf(ac: Value) -> Result<Value, String> {
        dispatch("performance", json!({"aircraft": ac, "drive": drive(1, 10.0, 6.0, 1000.0, "electric"), "battery": bat(3, 4.0), "env": {"avionics": 5.0}}))
    }

    /// Stall sonrası polar noktaları seyir sürüklemesini bozmamalı
    #[test]
    fn post_stall_points_are_dropped() {
        let mut p: Vec<(f64, f64)> = (0..14).map(|k| (0.1 * k as f64, 0.02 + 0.05 * (0.1 * k as f64).powi(2))).collect();
        let a = perf(json!({"mass": 2.0, "area": 0.4, "span": 1.7, "clMax": 1.3, "polar": p})).unwrap();
        p.extend([(1.22, 0.16), (1.12, 0.22), (1.02, 0.30)]);
        let b = perf(json!({"mass": 2.0, "area": 0.4, "span": 1.7, "clMax": 1.3, "polar": p})).unwrap();
        assert_eq!(a["points"], b["points"]);
    }

    /// Uygulama panic=abort ile derlenir: uç ve bozuk girdiler hata döndürmeli
    #[test]
    fn hostile_input_does_not_panic() {
        assert!(air_at(0.0, -300.0).is_err() && air_at(0.0, f64::NAN).is_err() && air_at(1e9, 0.0).is_err());
        let ac = json!({"mass": 2.0, "area": 0.4, "span": 1.7, "clMax": 1.2, "cd0": 0.035});
        let env = json!({"avionics": 5.0});
        let copter = json!({"drive": drive(4, 10.0, 4.5, 900.0, "slowfly"), "battery": bat(4, 5.0), "env": env, "mass": 1.8, "cda": 0.02});
        let base = [
            ("prop", json!({"prop": drive(1, 10.0, 5.0, 900.0, "electric")["prop"], "rpms": [6000.0]})),
            ("powertrain", json!({"drive": drive(1, 10.0, 5.0, 900.0, "electric"), "battery": bat(3, 3.0), "env": env, "speed": 10.0})),
            ("copter", copter.clone()),
            ("performance", json!({"aircraft": ac, "drive": drive(1, 10.0, 6.0, 1000.0, "electric"), "battery": bat(3, 4.0), "env": env})),
            ("mission", json!({"aircraft": ac, "drive": drive(1, 10.0, 6.0, 1000.0, "electric"), "battery": bat(4, 5.0), "env": env, "lift": copter, "phases": [{"kind": "hover", "time": 10.0}, {"kind": "transition"}, {"kind": "cruise", "speed": 14.0, "time": 60.0}]})),
        ];
        fn leaves(v: &Value, p: String, o: &mut Vec<String>) {
            match v {
                Value::Object(m) => m.iter().for_each(|(k, x)| leaves(x, format!("{p}/{k}"), o)),
                Value::Array(a) => a.iter().enumerate().for_each(|(k, x)| leaves(x, format!("{p}/{k}"), o)),
                _ => o.push(p),
            }
        }
        for (cmd, v) in base {
            let mut l = vec![];
            leaves(&v, String::new(), &mut l);
            for p in l {
                for x in [json!(0.0), json!(-1.0), json!(1e300), json!(1e-9), json!("NaN"), Value::Null] {
                    let mut w = v.clone();
                    *w.pointer_mut(&p).unwrap() = x;
                    let _ = dispatch(cmd, w);
                }
            }
        }
        for t in ["0 0 0\n1 0 0\n2 0 0", "0 -0.5 0.9\n1 0.9 0.01\n2.9 -0.9 0.9", "NaN NaN NaN", "1e-300 0 0\n1e-299 0 0\n0.1 0 0"] {
            for key in ["table", "geometry"] {
                let mut d = drive(1, 10.0, 5.0, 900.0, "electric");
                d["prop"][key] = json!(t);
                let _ = dispatch("powertrain", json!({"drive": d, "battery": bat(3, 3.0), "env": env, "speed": 20.0}));
            }
        }
    }
}
