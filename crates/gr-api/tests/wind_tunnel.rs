//! Sonlu kanat ↔ rüzgâr tüneli: NACA TN 1270 (Neely, Bollech, Westrick, Graham,
//! 1947), Tablo II, pürüzsüz hücum kenarı. Ok açısız, sivrilme 2.5, kök 4416/20/24,
//! uç 4412, açıklık 15 ft. Ara kesitler kök–uç doğrularıyla (ruled) çizilir.
use serde_json::{json, Value};

fn wing(ar: f64, root: f64, washout: f64, re: f64, ncrit: f64) -> Vec<(f64, f64, f64)> {
    // Basınçlı tünel (M < 0.25): aynı Re, düşük hız için model 2.3 kat büyütülür
    let semi = 2.3 * 4.572 / 2.0;
    let c0 = 2.0 * semi / ar / 0.7;
    let secs: Vec<Value> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|&y: &f64| {
            let k = 1.0 - 0.6 * y;
            let t = (root * (1.0 - y) + 12.0 * 0.4 * y) / k;
            // Çeyrek veter doğrusu oksuz; burulma doğrusal yüzeyden
            json!({"y": y * semi, "chord": c0 * k, "offset": 0.25 * c0 * (1.0 - k), "dihedral": 0.0, "twist": -washout * 0.4 * y / k, "airfoil": format!("naca:44{:02.0}", t)})
        })
        .collect();
    let mac = c0 * 2.0 / 3.0 * (1.0 + 0.4 + 0.16) / 1.4;
    let v = re * 1.461e-5 / mac;
    let r = gr_api::dispatch("wing_solve", json!({"sections": secs, "method": "llt", "speed": v.min(99.0), "ncrit": ncrit, "nHalf": 24, "alphas": (-4..=19).collect::<Vec<i32>>()})).unwrap();
    r["points"].as_array().unwrap().iter().filter(|p| p["converged"] == true).map(|p| (p["alpha"].as_f64().unwrap(), p["cl"].as_f64().unwrap(), p["cd"].as_f64().unwrap())).collect()
}

fn check(n: &str, ar: f64, root: f64, tw: f64, re: f64, m: [f64; 4], lim_max: f64) {
    let p = wing(ar, root, tw, re, 9.0);
    let at = |a: f64| p.iter().find(|q| q.0 == a).unwrap().1;
    let slope = (at(4.0) - at(-2.0)) / 6.0;
    let a0 = -2.0 - at(-2.0) / slope;
    let clm = p.iter().map(|q| q.1).fold(0.0, f64::max);
    let ld = p.iter().map(|q| q.1 / q.2).fold(0.0, f64::max);
    println!("{n}: CLmax {:+.1}% eğim {:+.1}% α0 {:+.2}° (L/D)max {:+.1}%", (clm / m[0] - 1.0) * 100.0, (slope / m[1] - 1.0) * 100.0, a0 - m[2], (ld / m[3] - 1.0) * 100.0);
    assert!((slope / m[1] - 1.0).abs() < 0.09 && (a0 - m[2]).abs() < 0.15 && (ld / m[3] - 1.0).abs() < 0.10 && (clm / m[0] - 1.0).abs() < lim_max);
}

// Ölçülen: CLmax, dCL/dα [1/°], α0 [°], (L/D)max
#[test]
fn tn1270_2_5_8_44_16() {
    check("2.5-8-44,16", 8.04, 16.0, 4.5, 4.32e6, [1.54, 0.0820, -2.9, 27.8], 0.06);
}
/// Dakikalar sürer: cargo test --release -- --ignored
#[test]
#[ignore]
fn tn1270_thicker_roots() {
    check("2.5-10-44,20", 10.05, 20.0, 3.5, 3.49e6, [1.43, 0.0860, -3.2, 31.6], 0.10);
    check("2.5-12-44,24", 12.06, 24.0, 3.0, 2.87e6, [1.27, 0.0870, -3.2, 33.4], 0.22);
}
