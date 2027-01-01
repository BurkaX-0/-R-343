// Firar kenarı ve iz durumunu yazdır
use gr_core::airfoil::{io::parse_dat, viscous::{solve_polar, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let mut o = ViscousOptions::new(1e6);
    o.cffac = 1.0.into();
    let al: f64 = a[2].parse().unwrap();
    let r = solve_polar(&f, &[0.0, al / 2.0, al], &o).pop().unwrap().unwrap();
    println!("Cl={:.4} Cd={:.5} conv={}", r.cl, r.cd, r.converged);
    for (nm, s) in [("üst", &r.upper), ("alt", &r.lower)] {
        let n = s.x.len();
        for q in n - 4..n {
            println!("{nm} x={:.4} ue={:.4} θ={:.3e} δ*={:.3e} H={:.3} Cf={:.2e}", s.x[q], s.ue[q], s.theta[q], s.dstar[q], s.hk[q], s.cf[q]);
        }
    }
    let w = &r.wake;
    for q in [0, 1, 2, 5, 10, w.x.len() - 1] {
        println!("iz x={:.4} ue={:.4} θ={:.3e} δ*={:.3e} H={:.3}", w.x[q], w.ue[q], w.theta[q], w.dstar[q], w.hk[q]);
    }
}
