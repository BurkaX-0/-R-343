// Düz levha: laminer → doğal geçiş (Ncrit 9) → türbülanslı. CSV: Re_x, Cf, Hk, turb
use gr_core::bl::march::{march, BlParams, Start};
fn main() {
    let p = BlParams { nu: 1e-6, ncrit: 9.0, cffac: 1.0.into() };
    let x: Vec<f64> = (0..600).map(|i| 1e-3 * (2e1f64 / 1e-3).powf(i as f64 / 599.0)).collect();
    let ue = vec![1.0; x.len()];
    let th0 = 0.664 * x[0] / (x[0] / p.nu).sqrt();
    let r = march(&x, &ue, Start::Laminar { theta: th0, hk: 2.591, n: 0.0 }, &p, 0.01);
    eprintln!("x_tr Re = {:?}", r.x_transition.map(|v| v / p.nu));
    for s in &r.stations {
        println!("{},{},{},{}", s.x / p.nu, s.cf, s.hk, s.turbulent as u8);
    }
}
