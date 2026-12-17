// Durma noktası çevresindeki ilk istasyonlar
use gr_core::airfoil::{naca::naca, viscous::{solve_viscous_robust, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = naca(&a[1], 400, false).unwrap().repanel(160);
    let o = ViscousOptions::new(1e6);
    let r = solve_viscous_robust(&f, a[2].parse().unwrap(), &o).unwrap();
    for (nm, s) in [("üst", &r.upper), ("alt", &r.lower)] {
        for i in 0..9 {
            println!("{nm} {i} x={:.5} ue={:.4} θ={:.3e} H={:.3} Cf={:.4e}", s.x[i], s.ue[i], s.theta[i], s.hk[i], s.cf[i]);
        }
    }
}
