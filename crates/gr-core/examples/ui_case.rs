// Arayüzdeki varsayılan geometriyle (dik kalınlık, 160 düğüm) polar
use gr_core::airfoil::{naca::naca, viscous::{solve_polar, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = naca(&a[1], 400, false).unwrap().repanel(160);
    let o = ViscousOptions::new(1e6);
    let al: Vec<f64> = (-4..=12).map(|v| v as f64).collect();
    let t = std::time::Instant::now();
    let r = solve_polar(&f, &al, &o);
    let bad: Vec<f64> = r.iter().zip(&al).filter(|(r, _)| !matches!(r, Ok(v) if v.converged)).map(|(_, a)| *a).collect();
    println!("NACA {}: yakınsamayan {:?}  ({:.1}s)", a[1], bad, t.elapsed().as_secs_f64());
}
