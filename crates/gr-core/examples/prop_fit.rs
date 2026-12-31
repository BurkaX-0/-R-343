//! Pala kesiti sabitlerini UIUC ölçümlerine uydurur (Nelder–Mead).
//! K=1: APC E 10x5 + 10x7 (denetim: 11x5.5, 9x4.5); K=0: APC SF 10x4.7
//! (denetim: 11x4.7).
use gr_core::propulsion::prop::*;
type Pt = (f64, f64, f64, f64); // J, rpm, CT, CP
fn csv(f: &str) -> Vec<Vec<f64>> {
    std::fs::read_to_string(format!("crates/gr-core/tests/data/uiuc/{f}.csv")).unwrap_or_default().lines().skip(1).map(|l| l.split(',').map(|v| v.parse().unwrap_or(f64::NAN)).collect()).collect()
}
fn load(name: &str, d: f64, p: f64, w: f64, rpm: &str) -> (Propeller, Vec<Pt>) {
    let mut q = Propeller::generic(name, d * 0.0254, p * 0.0254, 2, if name.contains("sf") { Family::SlowFly } else { Family::Electric }, w);
    let g = csv(&format!("{name}_geom"));
    if !g.is_empty() {
        q.stations = g.iter().map(|v| Station { r: v[0], c: v[1], beta: v[2] }).collect();
    }
    let mut pts: Vec<Pt> = csv(&format!("{name}_static")).iter().step_by(2).map(|v| (0.0, v[0], v[1], v[2])).collect();
    let r: f64 = rpm.parse().unwrap();
    pts.extend(csv(&format!("{name}_J_{rpm}rpm")).iter().filter(|v| v[1] > 0.005).map(|v| (v[0], r, v[1], v[2])));
    (q, pts)
}
fn err(q: &Propeller, pts: &[Pt]) -> (f64, f64, f64, f64) {
    let air = Air { rho: 1.18, mu: 1.83e-5, a: 345.0 };
    let (mut a, mut b, mut s, mut m) = (0.0, 0.0, 0.0, 0.0);
    let ns = pts.iter().filter(|p| p.0 == 0.0).count() as f64;
    for &(j, rpm, ct, cp) in pts {
        let r = q.solve(j * rpm / 60.0 * q.diameter, rpm, &air);
        let (e, f) = (r.ct - ct, r.cp - cp);
        a += (e / 0.1).powi(2);
        b += (f / 0.04).powi(2);
        if j == 0.0 { s += (e / ct) / ns; m += (f / cp) / ns; }
    }
    let n = pts.len() as f64;
    ((a / n).sqrt(), (b / n).sqrt(), s, m)
}
fn sect(x: &[f64]) -> Section {
    Section { cl0: x[0], cla: x[1], cl_max: x[2], cd0: x[3].abs(), cd2: x[4].abs(), cl_cd0: x[5], re_exp: -x[6].abs(), delay: x[7].abs(), plate: x[8].abs(), ..ELECTRIC_SECTION }
}
fn main() {
    let sets = [load("apcsf_10x4.7", 10.0, 4.7, 1.0, "6023"), load("apce_10x5", 10.0, 5.0, 1.0, "6005"), load("apce_10x7", 10.0, 7.0, 1.0, "6015"), load("apce_9x4.5", 9.0, 4.5, 1.0, "6018"), load("apcsf_11x4.7", 11.0, 4.7, 1.2, "6004"), load("apce_11x5.5", 11.0, 5.5, 1.0, "6000")];
    let has = |n: &str| !csv(&format!("{n}_geom")).is_empty();
    let cost = |x: &[f64]| -> f64 {
        if x[1] < 4.0 || x[1] > 8.5 || x[2] < 0.8 || x[2] > 2.2 { return 1e3; }
        let k: usize = std::env::var("K").unwrap().parse().unwrap();
        (if k == 0 { &sets[..1] } else { &sets[1..3] }).iter().map(|(q, p)| { let mut q = q.clone(); q.section = sect(x); let e = err(&q, p); e.0 * e.0 + e.1 * e.1 }).sum()
    };
    let n = 9;
    let x0 = vec![0.4, 7.0, 1.4, 0.022, 0.035, 0.45, 0.5, 1.0, 2.0];
    let mut s: Vec<(f64, Vec<f64>)> = (0..=n).map(|i| { let mut x = x0.clone(); if i > 0 { x[i - 1] *= 1.2; if i == 2 { x[1] = 5.2; } } (cost(&x), x) }).collect();
    for _ in 0..700 {
        s.sort_by(|a, b| a.0.total_cmp(&b.0));
        let c: Vec<f64> = (0..n).map(|k| s[..n].iter().map(|q| q.1[k]).sum::<f64>() / n as f64).collect();
        let mv = |t: f64| { let x: Vec<f64> = (0..n).map(|k| c[k] + t * (s[n].1[k] - c[k])).collect(); (cost(&x), x) };
        let r = mv(-1.0);
        if r.0 < s[0].0 { let e = mv(-2.0); s[n] = if e.0 < r.0 { e } else { r }; }
        else if r.0 < s[n - 1].0 { s[n] = r; }
        else { let k = mv(0.5); if k.0 < s[n].0 { s[n] = k; } else { let b = s[0].1.clone(); for q in s.iter_mut().skip(1) { q.1 = (0..n).map(|k| 0.5 * (q.1[k] + b[k])).collect(); q.0 = cost(&q.1); } } }
    }
    println!("{:.5} {:.4?}", s[0].0, s[0].1);
    for (q, p) in &sets {
        let mut q = q.clone();
        q.section = sect(&s[0].1);
        let e = err(&q, p);
        println!("{} geom={} n={} rmsCT/0.1={:.3} rmsCP/0.04={:.3} static bias CT {:+.1}% CP {:+.1}%", q.name, has(&q.name), p.len(), e.0, e.1, e.2 * 100.0, e.3 * 100.0);
        let air = Air { rho: 1.18, mu: 1.83e-5, a: 345.0 };
        for &(j, rpm, ct, cp) in p.iter().step_by(4) { let r = q.solve(j * rpm / 60.0 * q.diameter, rpm, &air); print!(" {j:.2}@{rpm:.0}:{ct:.3}>{:.3},{cp:.3}>{:.3}", r.ct, r.cp); }
        println!();
    }
}
