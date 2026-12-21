// Poların son noktası için firar kenarı ve iz başı sınır tabakası dökümü
use gr_core::airfoil::{db, viscous::{solve_polar, ViscousOptions, SurfaceData}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = if let Some(p) = a[1].strip_prefix("file:") { gr_core::airfoil::io::parse_dat(&std::fs::read_to_string(p).unwrap()).unwrap() } else { db::get(&a[1]).unwrap().airfoil().normalized().repanel(160) };
    let mut o = ViscousOptions::new(a[2].parse().unwrap());
    o.cffac = 1.0;
    let al: Vec<f64> = a[3..].iter().map(|v| v.parse().unwrap()).collect();
    let r = solve_polar(&f, &al, &o).pop().unwrap().unwrap();
    println!("Cl={:.4} conv={}", r.cl, r.converged);
    let show = |nm: &str, s: &SurfaceData, idx: Vec<usize>| for i in idx {
        println!("{nm} x={:.4} ue={:.4} θ={:.3e} δ*={:.3e} H={:.3} cf={:+.2e}", s.x[i], s.ue[i], s.theta[i], s.dstar[i], s.hk[i], s.cf[i]);
    };
    let nu = r.upper.x.len(); let nl = r.lower.x.len(); let nwk = r.wake.x.len();
    show("U", &r.upper, (nu - 4..nu).collect());
    show("L", &r.lower, (nl - 4..nl).collect());
    show("W", &r.wake, (0..nwk).collect());
}
