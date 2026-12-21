//! Kütüphanede sağlamlık taraması: her N. profil, verilen Re ve α'larda.
use gr_core::airfoil::{db, viscous::{solve_polar, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let step: usize = a[1].parse().unwrap();
    let re: f64 = a[2].parse().unwrap();
    let al: Vec<f64> = a[3..].iter().map(|v| v.parse().unwrap()).collect();
    let o = ViscousOptions::new(re);
    let (mut tot, mut bad) = (0, 0);
    for e in db::all().iter().step_by(step) {
        let f = e.airfoil().normalized().repanel(160);
        let r = solve_polar(&f, &al, &o);
        let fails: Vec<f64> = r.iter().zip(&al).filter(|(r, _)| !matches!(r, Ok(v) if v.converged)).map(|(_, a)| *a).collect();
        tot += 1;
        if !fails.is_empty() {
            bad += 1;
            println!("YAKINSAMADI {:<14} t={:.3} m={:.3} mx={:.2} α={fails:?}", e.id, e.thickness, e.camber, e.camber_x);
        }
    }
    println!("toplam {tot}, sorunlu {bad}");
}
