use gr_core::airfoil::{naca::{naca_with, ThicknessMode}, viscous::*};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let af = if let Some(id) = a[1].strip_prefix('@') { gr_core::airfoil::db::get(id).unwrap().airfoil() } else { naca_with(&a[1], 200, false, ThicknessMode::Vertical).unwrap() }.normalized().repanel(a[3].parse().unwrap());
    let mut o = ViscousOptions { re: a[2].parse().unwrap(), ..ViscousOptions::new(1e6) };
    if let Some(g) = a.get(4) { o.cffac.gb = g.parse().unwrap(); }
    if let Some(g) = a.get(5) { o.give_up = g.parse().unwrap(); }
    let t = std::time::Instant::now();
    let al: Vec<f64> = (-4..=16).map(|a| a as f64).collect();
    for (x, r) in al.iter().zip(solve_polar(&af, &al, &o)) {
        match r { Ok(r) => println!("{x} {} cl {:.4} cd {:.5} xtr {:.3} {:.3}", r.converged, r.cl, r.cd, r.xtr_upper, r.xtr_lower), Err(e) => println!("{x} {e:?}") }
    }
    println!("{:.1}s", t.elapsed().as_secs_f64());
}
