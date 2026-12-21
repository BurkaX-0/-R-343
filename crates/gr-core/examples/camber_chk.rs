use gr_core::airfoil::{edit::camber_line, naca::{naca_with, ThicknessMode}};
fn main() {
    let xs: Vec<f64> = (0..=20).map(|i| 0.5 * (1.0 - (std::f64::consts::PI * i as f64 / 20.0).cos())).collect();
    let yc = |x: f64| { let (m, p) = (0.04, 0.4); if x < p { m / (p * p) * (2.0 * p * x - x * x) } else { m / ((1.0 - p) * (1.0 - p)) * (1.0 - 2.0 * p + 2.0 * p * x - x * x) } };
    for mode in [ThicknessMode::Perpendicular, ThicknessMode::Vertical] {
        let a = naca_with("4412", 200, false, mode).unwrap();
        let c = camber_line(&a, &xs);
        let err = xs.iter().zip(&c).map(|(x, z)| (z - yc(*x)).abs()).fold(0.0f64, f64::max);
        let te = c.last().unwrap();
        println!("{mode:?}: maks hata {err:.2e}, TE z {te:.2e}, x=0.95 {:.5}/{:.5}", c[19], yc(xs[19]));
    }
}
