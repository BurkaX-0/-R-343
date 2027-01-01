//! Akış alanı ve ısı geçişi komutları (görselleştirme).
use gr_core::airfoil::field::{surface_heat, Field, Gas};
use gr_core::airfoil::viscous::{solve_viscous_robust, ViscousOptions};
use gr_core::airfoil::Airfoil;
use gr_core::atmosphere::isa_with_offset;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FieldArgs {
    x: Vec<f64>,
    y: Vec<f64>,
    alpha: f64,
    #[serde(default = "nx")]
    nx: usize,
    #[serde(default = "ny")]
    ny: usize,
    #[serde(default = "lines")]
    lines: usize,
}
fn nx() -> usize {
    150
}
fn ny() -> usize {
    90
}
fn lines() -> usize {
    22
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeatArgs {
    x: Vec<f64>,
    y: Vec<f64>,
    alpha: f64,
    /// [m], [m/s], [m], [K]
    chord: f64,
    speed: f64,
    #[serde(default)]
    altitude: f64,
    #[serde(default)]
    delta_t: f64,
    /// Yüzey sıcaklığı [°C]: ısı kaybı için
    #[serde(default)]
    surface_temp: Option<f64>,
    #[serde(default = "nine")]
    ncrit: f64,
}
fn nine() -> f64 {
    9.0
}

fn args<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("invalid arguments: {e}"))
}

fn foil(x: Vec<f64>, y: Vec<f64>) -> Result<Airfoil, String> {
    if x.len() > 1001 {
        return Err("too many points".into());
    }
    Airfoil::new("", x, y).map_err(|e| e.to_string())
}

/// Pencere (veter birimi): x −0.5…1.6, y ±0.63
const WIN: [f64; 4] = [-0.5, 1.6, -0.63, 0.63];

pub fn dispatch(cmd: &str, input: Value) -> Result<Value, String> {
    match cmd {
        "flow_field" => {
            let a: FieldArgs = args(input)?;
            if !(a.alpha.is_finite() && a.alpha.abs() <= 30.0) {
                return Err("angle of attack out of range (±30°)".into());
            }
            let (nx, ny, nl) = (a.nx.clamp(10, 300), a.ny.clamp(10, 200), a.lines.clamp(2, 60));
            let f = Field::new(&foil(a.x, a.y)?, a.alpha).ok_or("singular panel system (check geometry)")?;
            let [x0, x1, y0, y1] = WIN;
            let mut v = Vec::with_capacity(nx * ny);
            for j in 0..ny {
                let y = y1 - (y1 - y0) * (j as f64 + 0.5) / ny as f64;
                for i in 0..nx {
                    let x = x0 + (x1 - x0) * (i as f64 + 0.5) / nx as f64;
                    if f.inside(x, y) {
                        v.push(Value::Null);
                    } else {
                        let (p, q) = f.velocity(x, y);
                        v.push(json!((p.hypot(q) * 1e4).round() / 1e4));
                    }
                }
            }
            // Girişte serbest akıma dik eşit aralık → çizgiler arası debi eşit
            let sl: Vec<Vec<[f64; 2]>> = (0..nl)
                .map(|k| {
                    let y = y0 + (y1 - y0) * (k as f64 + 0.5) / nl as f64;
                    f.streamline(x0, y - 0.5 * a.alpha.to_radians().tan(), 0.012, x1).into_iter().step_by(2).map(|p| p.map(|c| (c * 1e4).round() / 1e4)).collect()
                })
                .collect();
            Ok(json!({"window": WIN, "nx": nx, "ny": ny, "speed": v, "lines": sl}))
        }
        "heat" => {
            let a: HeatArgs = args(input)?;
            if !(a.chord > 0.0 && a.chord < 100.0 && a.speed > 0.0 && a.speed < 250.0 && a.alpha.is_finite()) {
                return Err("chord must be 0–100 m and speed 0–250 m/s".into());
            }
            let atm = isa_with_offset(a.altitude, a.delta_t).map_err(|_| "altitude or temperature out of range".to_string())?;
            let re = a.speed * a.chord / atm.kinematic_viscosity;
            if re < 1e3 {
                return Err("Reynolds number below 1000: increase chord or speed".into());
            }
            let f = foil(a.x, a.y)?;
            let mut o = ViscousOptions::new(re);
            o.ncrit = a.ncrit.clamp(0.5, 20.0);
            let m = a.speed / atm.speed_of_sound;
            o.mach = if m > 0.1 { m.min(0.75) } else { 0.0 };
            let r = solve_viscous_robust(&f, a.alpha, &o).map_err(|e| format!("{e:?}"))?;
            if !r.converged {
                return Err("the viscous solution did not converge at this angle".into());
            }
            let g = Gas::air(atm.density, atm.dynamic_viscosity, atm.temperature);
            let h = surface_heat(&f, &r, a.speed, a.chord, &g);
            // Yüzey boyunca (yay uzunluğu) ortalama; y, profilin o yüzünden okunur
            let le = (0..f.x.len()).min_by(|&i, &j| f.x[i].total_cmp(&f.x[j])).unwrap_or(0);
            let y_at = |upper: bool, x: f64| -> f64 {
                let r = if upper { 0..le } else { le..f.x.len() - 1 };
                r.into_iter()
                    .find(|&i| (f.x[i] - x) * (f.x[i + 1] - x) <= 0.0 && f.x[i] != f.x[i + 1])
                    .map_or(0.0, |i| f.y[i] + (x - f.x[i]) / (f.x[i + 1] - f.x[i]) * (f.y[i + 1] - f.y[i]))
            };
            let mean = |s: &[[f64; 2]], upper: bool| -> (f64, f64) {
                let (mut q, mut l) = (0.0, 0.0);
                for w in s.windows(2) {
                    let d = (w[1][0] - w[0][0]).hypot(y_at(upper, w[1][0]) - y_at(upper, w[0][0]));
                    q += 0.5 * (w[0][1] + w[1][1]) * d;
                    l += d;
                }
                (if l > 0.0 { q / l } else { 0.0 }, l)
            };
            let ((mu, su), (ml, sl)) = (mean(&h[0], true), mean(&h[1], false));
            // Birim açıklıkta ısı kaybı [W/m]
            let tinf = atm.temperature - 273.15;
            // Türbülanslı/laminer ortalama geri kazanım ≈ 0.87
            let trec = tinf + 0.87 * a.speed * a.speed / (2.0 * g.cp);
            let loss = a.surface_temp.filter(|t| t.is_finite()).map(|t| (mu * su + ml * sl) * a.chord * (t - trec));
            Ok(json!({"re": re, "airTemp": tinf, "recoveryTemp": trec, "upper": h[0], "lower": h[1], "meanUpper": mu, "meanLower": ml, "nose": h[0].first().map(|q| q[1]),
                "xtrUpper": r.xtr_upper, "xtrLower": r.xtr_lower, "loss": loss, "k": g.k}))
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_and_heat() {
        let f = crate::dispatch("naca", json!({"designation": "0012", "panels": 120})).unwrap();
        let r = dispatch("flow_field", json!({"x": f["x"], "y": f["y"], "alpha": 4.0, "nx": 30, "ny": 20, "lines": 8})).unwrap();
        assert_eq!(r["speed"].as_array().unwrap().len(), 600);
        assert!(r["speed"].as_array().unwrap().iter().any(|v| v.is_null()) && r["lines"].as_array().unwrap().len() == 8);
        let h = dispatch("heat", json!({"x": f["x"], "y": f["y"], "alpha": 2.0, "chord": 0.25, "speed": 20.0, "surfaceTemp": 25.0})).unwrap();
        // Burun: silindir durma noktası, r = 1.1019·t² ; Nu_D ≈ 1.14·Re_D^½·Pr^0.4
        let d = 2.0 * 1.1019 * 0.12 * 0.12 * 0.25;
        let e = 1.14 * (20.0 * d / 1.4607e-5f64).sqrt() * 0.71f64.powf(0.4) * 0.0253 / d;
        let n = h["nose"].as_f64().unwrap();
        assert!((n / e - 1.0).abs() < 0.25, "{n} {e}");
        assert!(h["loss"].as_f64().unwrap() > 0.0);
        assert!(dispatch("heat", json!({"x": f["x"], "y": f["y"], "alpha": 2.0, "chord": 0.0, "speed": 20.0})).is_err());
    }
}
