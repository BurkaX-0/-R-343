// Türbülanslı düz levha: Cf çarpanı taraması, White ve Kármán–Schoenherr'e göre hata
use gr_core::bl::march::{march, BlParams, Start};
fn main() {
    for k in 0..9 {
        let f = 1.0 + 0.02 * k as f64;
        let p = BlParams { nu: 1e-7, ncrit: 9.0, cffac: gr_core::bl::closure::Cal { cf: f, gb: 0.90 } };
        let x: Vec<f64> = (0..500).map(|i| 1e-3 * (1e3f64).powf(i as f64 / 499.0)).collect();
        let ue = vec![1.0; x.len()];
        let rex0 = x[0] / p.nu;
        let r = march(&x, &ue, Start::Turbulent { theta: 0.036 * x[0] * rex0.powf(-0.2), hk: 1.4 }, &p, 0.005);
        let (mut emin, mut emax): (f64, f64) = (1.0, -1.0);
        for s in r.stations.iter().filter(|s| s.x / p.nu > 1e6) {
            let rex = s.x / p.nu;
            let white = 0.455 / (0.06 * rex).ln().powi(2);
            let e = s.cf / white - 1.0;
            emin = emin.min(e);
            emax = emax.max(e);
        }
        // toplam sürükleme (bir yüz) Re_L = 1e7: Kármán–Schoenherr 1/√Cf = 4.13 log10(Re·Cf)
        let th = r.stations.last().unwrap().theta;
        let cd = 2.0 * th;
        let mut ks: f64 = 0.002;
        for _ in 0..50 { ks = (1.0 / (4.13 * (1e7 * ks).log10())).powi(2); }
        println!("cffac={f:.2}  yerel Cf/White−1: {:+.3} … {:+.3}   Cd(Re=1e7)/Kármán–Schoenherr−1: {:+.3}", emin, emax, cd / ks - 1.0);
    }
}
