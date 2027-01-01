//! Görev profili ve enerji bütçesi: fazlar bataryaya sırayla uygulanır.
//! Quadplane: askı rotorları + ileri itki; geçiş zaman adımıyla çözülür.

use super::copter::Copter;
use super::electric::Battery;
use super::performance::{Aircraft, Power, G};
use super::prop::Air;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// Dikey: süre [s], dikey hız [m/s] (+ yukarı)
    Hover { time: f64, climb: f64 },
    /// Askıdan 1.2·V_stall'a
    TransitionOut,
    /// Seyirden askıya
    TransitionBack,
    /// Kanatla düz uçuş: hız, süre
    Cruise { v: f64, time: f64 },
    /// Kanatla tırmanma/alçalma: hız, dikey hız, irtifa farkı [m]
    Climb { v: f64, rate: f64, height: f64 },
    /// Yerde / takılı bekleme (yalnız aviyonik)
    Idle { time: f64 },
}

#[derive(Debug, Clone, Copy)]
pub struct PhaseResult {
    pub time: f64,
    pub distance: f64,
    pub energy_wh: f64,
    pub power: f64,
    pub power_max: f64,
    pub soc_end: f64,
    pub v_batt_min: f64,
    pub i_max: f64,
    /// "ok" | "thrust" (itki yetmiyor) | "battery" | "stall" | "no_transition"
    pub status: &'static str,
}

pub struct Vehicle<'a> {
    pub ac: &'a Aircraft,
    pub fwd: &'a Power,
    /// Quadplane kaldırma sistemi; sabit kanatta None
    pub lift: Option<&'a Copter>,
    /// Seyirde duran rotor ve kolların ek CdA'sı [m²]
    pub lift_cda: f64,
}

struct Run<'a> {
    bat: &'a Battery,
    soc: f64,
    r: PhaseResult,
}

impl Run<'_> {
    /// `dt` boyunca P çek; batarya veremezse false
    fn draw(&mut self, p: f64, dt: f64, dist: f64) -> bool {
        let Some((i, v)) = self.bat.at_power(p, self.soc.max(0.0)) else {
            self.r.status = "battery";
            return false;
        };
        self.r.v_batt_min = self.r.v_batt_min.min(v);
        self.r.i_max = self.r.i_max.max(i);
        self.r.power_max = self.r.power_max.max(p);
        self.r.time += dt;
        self.r.distance += dist;
        self.r.energy_wh += p * dt / 3600.0;
        self.soc -= i * dt / 3600.0 / self.bat.capacity() / self.bat.energy_factor();
        if self.soc <= 0.0 || v < self.bat.cutoff_cell() * self.bat.series as f64 {
            self.r.status = "battery";
            return false;
        }
        true
    }
}

fn ac_with_lift(v: &Vehicle) -> Aircraft {
    Aircraft { cda_extra: v.ac.cda_extra + v.lift_cda, ..v.ac.clone() }
}

/// Kanatla uçuş için ileri itki gücü [W] (aviyonik dahil); itki yetmezse None
fn wing_power(ac: &Aircraft, pw: &Power, v: f64, rate: f64, air: &Air, soc: f64) -> Option<f64> {
    let s = (rate / v).clamp(-1.0, 1.0);
    let q = 0.5 * air.rho * v * v;
    let w = ac.mass * G;
    let cl = w * (1.0 - s * s).sqrt() / (q * ac.area);
    let need = q * (ac.area * ac.polar.cd(cl) + ac.cda_extra) + w * s;
    if need <= 0.0 {
        return Some(pw.avionics_w);
    }
    let n = pw.drive.count as f64;
    pw.drive.at_thrust(v, need / n, pw.ambient_c, air, &pw.battery, soc, pw.avionics_w).map(|o| o.0.p_batt * n + pw.avionics_w)
}

/// `air_at(h)`: kalkış noktasının `h` metre üstündeki hava; her faz orta
/// yüksekliğindeki havayla çözülür.
pub fn fly(veh: &Vehicle, bat: &Battery, phases: &[Phase], air_at: &dyn Fn(f64) -> Air, start_soc: f64) -> Vec<PhaseResult> {
    let mut out = Vec::new();
    let mut soc = start_soc;
    let ac = ac_with_lift(veh);
    let mut h = 0.0;
    for ph in phases {
        let dh = match *ph {
            Phase::Hover { time, climb } => climb * time,
            Phase::Climb { rate, height, .. } => height.abs() * rate.signum(),
            _ => 0.0,
        };
        let air = &air_at(h + 0.5 * dh);
        h += dh;
        let v_tr = 1.2 * ac.v_stall(air.rho);
        let blank = PhaseResult { time: 0.0, distance: 0.0, energy_wh: 0.0, power: 0.0, power_max: 0.0, soc_end: soc, v_batt_min: f64::INFINITY, i_max: 0.0, status: "ok" };
        let mut run = Run { bat, soc, r: blank };
        // Güç, SoC %1 değişince yeniden çözülür; batarya ≤ 5 s adımlarla ilerler
        let hold = |run: &mut Run, time: f64, vx: f64, power: &dyn Fn(f64) -> Result<f64, &'static str>| {
            let n = (time / 5.0).ceil().max(20.0);
            let dt = time / n;
            let (mut at, mut p) = (f64::INFINITY, 0.0);
            for _ in 0..n as usize {
                if (at - run.soc).abs() > 0.01 {
                    at = run.soc;
                    match power(at.max(0.0)) {
                        Ok(v) => p = v,
                        Err(e) => {
                            run.r.status = e;
                            return;
                        }
                    }
                }
                if !run.draw(p, dt, vx * dt) {
                    return;
                }
            }
        };
        let slow = |v: f64| v < ac.v_stall(air.rho);
        match *ph {
            Phase::Idle { time } => hold(&mut run, time, 0.0, &|_| Ok(veh.fwd.avionics_w.max(0.01))),
            Phase::Hover { time, climb } => match veh.lift {
                None => run.r.status = "thrust",
                // Tırmanışta momentum kuramıyla ek güç, alçalışta askı gücü
                Some(c) => hold(&mut run, time, 0.0, &|soc| {
                    let (o, ..) = c.rotor_state(c.mass * G, 0.0, 0.0, air, soc, c.avionics_w).ok_or("battery")?;
                    if o.throttle > 1.0 {
                        return Err("thrust");
                    }
                    let k = if climb > 0.0 { 1.0 + climb_extra(c, climb, air) } else { 1.0 };
                    Ok(o.p_batt * c.drive.count as f64 * k + c.avionics_w)
                }),
            },
            Phase::Cruise { v, .. } | Phase::Climb { v, .. } if slow(v) => run.r.status = "stall",
            Phase::Cruise { v, time } => hold(&mut run, time, v, &|soc| wing_power(&ac, veh.fwd, v, 0.0, air, soc).ok_or("thrust")),
            Phase::Climb { v, rate, height } => {
                let vx = (v * v - rate * rate).max(0.0).sqrt();
                hold(&mut run, (height / rate).abs(), vx, &|soc| wing_power(&ac, veh.fwd, v, rate, air, soc).ok_or("thrust"));
            }
            Phase::TransitionOut | Phase::TransitionBack => match veh.lift {
                None => run.r.status = "no_transition",
                Some(c) => transition(&mut run, veh, &ac, c, air, v_tr, *ph == Phase::TransitionOut),
            },
        }
        let mut r = run.r;
        r.power = if r.time > 0.0 { r.energy_wh * 3600.0 / r.time } else { 0.0 };
        r.soc_end = run.soc;
        soc = run.soc;
        let bad = r.status != "ok";
        out.push(r);
        if bad {
            break;
        }
    }
    out
}

/// Dikey tırmanışta güç artış oranı: λ = Vc/2 + √(Vc²/4 + vh²) (momentum)
fn climb_extra(c: &Copter, vc: f64, air: &Air) -> f64 {
    let t = c.mass * G / c.drive.count as f64;
    let vh = (t / (2.0 * air.rho * c.disk_area())).sqrt();
    let l = vc / 2.0 + (vc * vc / 4.0 + vh * vh).sqrt();
    // İndüklenmiş pay ≈ 0.7 (FM); profil gücü değişmez
    0.7 * (l / vh - 1.0)
}

/// Kanat, CL ≤ 0.8·CL_max ile taşıyabildiğini taşır; kalanı rotorlar.
fn transition(run: &mut Run, veh: &Vehicle, ac: &Aircraft, c: &Copter, air: &Air, v_tr: f64, out: bool) {
    let w = ac.mass * G;
    let dt = 0.1;
    let mut v = if out { 0.0 } else { v_tr };
    let nf = veh.fwd.drive.count as f64;
    let nl = c.drive.count as f64;
    // İki sistem aynı bataryayı çeker: gerilim düşümü toplam güçle hesaplanır
    let mut p_fwd = 0.0;
    for k in 0.. {
        let done = if out { v >= v_tr } else { v <= 0.5 };
        if done {
            break;
        }
        if k as f64 * dt > 60.0 {
            run.r.status = "no_transition";
            return;
        }
        let q = 0.5 * air.rho * v * v;
        let lw = w.min(q * ac.area * 0.8 * ac.cl_max);
        let cl = if q > 0.0 { lw / (q * ac.area) } else { 0.0 };
        let drag = q * (ac.area * ac.polar.cd(cl) + ac.cda_extra) + 0.02 * (w - lw) * (v / v_tr);
        // Rotorlar
        let Some((o, ..)) = c.rotor_state((w - lw).max(0.02 * w), 0.0, v, air, run.soc.max(0.0), c.avionics_w + p_fwd) else {
            run.r.status = "battery";
            return;
        };
        if o.throttle > 1.0 {
            run.r.status = "thrust";
            return;
        }
        let mut p = o.p_batt * nl + c.avionics_w;
        let mut a = -drag / ac.mass;
        if out {
            let d = &veh.fwd.drive;
            let Some((f, _)) = d.with_heat(v, veh.fwd.ambient_c, air, |t| d.at_throttle(v, 1.0, air, run.bat, run.soc.max(0.0), t, p)) else {
                run.r.status = "battery";
                return;
            };
            p_fwd = f.p_batt * nf;
            p += p_fwd;
            a += f.prop.thrust * nf / ac.mass;
            if a < 0.05 {
                run.r.status = "no_transition";
                return;
            }
        } else {
            // Geri geçiş: sürükleme düşük hızda küçülür; rotorlar geriye 8°'ye dek yatar
            a -= G * 8f64.to_radians().tan() * (1.0 - lw / w);
        }
        if !run.draw(p, dt, v * dt) {
            return;
        }
        v += a * dt;
    }
}

#[cfg(test)]
mod tests {
    use super::super::copter::Copter;
    use super::super::electric::*;
    use super::super::performance::*;
    use super::super::prop::*;
    use super::super::Drive;
    use super::*;

    fn setup() -> (Aircraft, Power, Copter, Air) {
        let air = Air { rho: 1.225, mu: 1.79e-5, a: 340.3 };
        let bat = Battery { chemistry: Chemistry::LiPo, series: 6, parallel: 1, cell_ah: 10.0, c_rate: 30.0, r_cell: 0.002, mass: 1.3, temp_c: 25.0 };
        let ac = Aircraft { mass: 6.0, area: 0.6, polar: DragPolar::Parabolic { cd0: 0.03, k: 0.05 }, cl_max: 1.3, cda_extra: 0.0 };
        let drv = |kv: f64, d: f64, p: f64, n: usize, f| Drive { motor: Motor { name: "".into(), kv, rm: 0.05, i0: 0.8, v0: 10.0, i_max: 40.0, p_max: 0.0, mass: 0.15 }, esc: Esc::typical(40.0), prop: Propeller::generic("", d * 0.0254, p * 0.0254, 2, f, 1.0), count: n, gear: 1.0 };
        let pw = Power { drive: drv(500.0, 13.0, 8.0, 1, Family::Electric), battery: bat.clone(), avionics_w: 8.0, reserve: 0.2, ambient_c: 15.0 };
        let c = Copter { drive: drv(400.0, 15.0, 5.0, 4, Family::SlowFly), battery: bat, mass: 6.0, coaxial: None, cda: 0.03, avionics_w: 8.0, reserve: 0.2, ambient_c: 15.0 };
        (ac, pw, c, air)
    }

    #[test]
    fn quadplane_mission_balances_energy() {
        let (ac, pw, c, air) = setup();
        let veh = Vehicle { ac: &ac, fwd: &pw, lift: Some(&c), lift_cda: 0.004 };
        let ph = [Phase::Hover { time: 20.0, climb: 2.0 }, Phase::TransitionOut, Phase::Cruise { v: 18.0, time: 600.0 }, Phase::TransitionBack, Phase::Hover { time: 30.0, climb: -1.0 }];
        let r = fly(&veh, &pw.battery, &ph, &|_| air, 1.0);
        assert_eq!(r.len(), 5, "{r:#?}");
        assert!(r.iter().all(|p| p.status == "ok"), "{r:#?}");
        assert!(r[0].power > 3.0 * r[2].power, "askı {} seyir {}", r[0].power, r[2].power);
        assert!(r[1].time > 1.0 && r[1].time < 15.0 && (r[2].distance - 10800.0).abs() < 1.0);
        // SoC düşüşü çekilen enerjiyle tutarlı (OCV ≈ 3.5–4.2 V)
        let e: f64 = r.iter().map(|p| p.energy_wh).sum();
        let ds = 1.0 - r[4].soc_end;
        let v = e / (ds * 10.0 * pw.battery.energy_factor()) / 6.0;
        assert!(v > 3.5 && v < 4.2, "{v}");
        // Çok uzun görev bataryayı bitirir ve orada durur
        let r = fly(&veh, &pw.battery, &[Phase::Cruise { v: 18.0, time: 1e5 }, Phase::Hover { time: 10.0, climb: 0.0 }], &|_| air, 1.0);
        assert!(r.len() == 1 && r[0].status == "battery");
        // Askıda boşalma süresi: enerji / güç ile uyumlu (adım boyu hatası yok)
        let r = fly(&veh, &pw.battery, &[Phase::Hover { time: 36000.0, climb: 0.0 }], &|_| air, 0.5)[0];
        assert!((r.energy_wh / (0.5 * pw.battery.energy_wh() * pw.battery.energy_factor()) - 0.93).abs() < 0.08, "{r:?}");
        let r = fly(&veh, &pw.battery, &[Phase::Cruise { v: 5.0, time: 10.0 }], &|_| air, 1.0);
        assert_eq!(r[0].status, "stall");
    }

    #[test]
    fn performance_sweep_is_consistent() {
        let (ac, pw, _, air) = setup();
        let (pts, s) = sweep(&ac, &pw, &air, 24);
        let vmax = s.v_max.unwrap();
        let (t, d) = (pw.thrust(vmax, &air, 0.6), ac.level(vmax, air.rho).1);
        assert!((t / d - 1.0).abs() < 0.01, "{t} {d}");
        assert!(s.best_range.unwrap().0 > s.best_time.unwrap().0);
        assert!(s.best_climb.unwrap().1 > 1.0 && s.v_stall < vmax);
        // Seyirde pervane itkisi = sürükleme
        let c = pts.iter().find_map(|p| p.cruise.map(|c| (c.0.prop.thrust, p.drag))).unwrap();
        assert!((c.0 / c.1 - 1.0).abs() < 1e-6);
    }

    /// V_stall yakınında itki yetmeyip daha hızlıda yetiyorsa zarfın tamamı bulunur
    #[test]
    fn envelope_beyond_the_back_side() {
        let (_, pw, _, air) = setup();
        // İndüklenmiş sürüklemesi büyük uçak
        let mut ac = Aircraft { mass: 6.0, area: 0.6, polar: DragPolar::Parabolic { cd0: 0.02, k: 0.16 }, cl_max: 2.0, cda_extra: 0.0 };
        while pw.thrust(1.3 * ac.v_stall(1.225), &air, 0.6) > ac.level(1.3 * ac.v_stall(1.225), 1.225).1 {
            ac.mass *= 1.05;
        }
        let vs = ac.v_stall(1.225);
        let (_, s) = sweep(&ac, &pw, &air, 32);
        let (lo, hi) = (s.v_min.unwrap(), s.v_max.unwrap());
        assert!(lo > 1.25 * vs && hi > 1.5 * vs, "{vs} {lo} {hi}");
        for v in [lo, hi] {
            assert!((pw.thrust(v, &air, 0.6) / ac.level(v, 1.225).1 - 1.0).abs() < 0.01);
        }
        assert!(pw.thrust(hi * 1.03, &air, 0.6) < ac.level(hi * 1.03, 1.225).1);
    }

    /// Geçişte iki itki sistemi aynı bataryayı çeker: ileri motor, rotor yükünün
    /// düşürdüğü gerilimle çalışır
    #[test]
    fn transition_sees_combined_sag() {
        let (ac, mut pw, mut c, air) = setup();
        pw.battery.r_cell = 0.004;
        c.battery.r_cell = 0.004;
        let veh = Vehicle { ac: &ac, fwd: &pw, lift: Some(&c), lift_cda: 0.0 };
        let r = fly(&veh, &pw.battery, &[Phase::TransitionOut], &|_| air, 1.0)[0];
        let hover = c.rotor_state(6.0 * G, 0.0, 0.0, &air, 1.0, 0.0).unwrap().0.p_batt * 4.0;
        let alone = pw.full(0.0, &air, 1.0).unwrap().0.p_batt;
        assert!(r.status == "ok" && r.power_max < hover + alone, "{} {}", r.power_max, hover + alone);
        assert!((r.power * r.time / 3600.0 - r.energy_wh).abs() < 1e-9);
    }

    /// Tırmanıştan sonraki seyir, ince havada çözülür
    #[test]
    fn density_follows_the_climb() {
        let (ac, pw, _, air) = setup();
        let veh = Vehicle { ac: &ac, fwd: &pw, lift: None, lift_cda: 0.0 };
        let ph = [Phase::Climb { v: 18.0, rate: 2.0, height: 1000.0 }, Phase::Cruise { v: 18.0, time: 60.0 }];
        let at = |h: f64| Air { rho: air.rho * (1.0 - 0.09 * h / 1000.0), ..air };
        let r = fly(&veh, &pw.battery, &ph, &at, 1.0);
        let one = fly(&veh, &pw.battery, &ph[1..], &|_| at(1000.0), r[0].soc_end);
        let low = fly(&veh, &pw.battery, &ph[1..], &|_| air, r[0].soc_end);
        assert!((r[1].power / one[0].power - 1.0).abs() < 1e-9 && (r[1].power / low[0].power - 1.0).abs() > 1e-3);
    }
}
