use gr_core::airfoil::{io::parse_dat, viscous::{solve_viscous, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let mut o = ViscousOptions::new(a[2].parse().unwrap());
    o.cffac = 1.0.into();
    let r = solve_viscous(&f, a[3].parse().unwrap(), &o).unwrap();
    println!("conv={} Cd={:.5}", r.converged, r.cd);
    let s = &r.upper;
    for i in (0..s.x.len()).step_by(8) {
        println!("üst x={:.3} ue={:.3} θ={:.2e} H={:.2} Cf={:+.1e}", s.x[i], s.ue[i], s.theta[i], s.hk[i], s.cf[i]);
    }
}
