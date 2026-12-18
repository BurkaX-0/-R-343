use gr_core::airfoil::{io::parse_dat, viscous::{solve_polar, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = a.get(2).cloned().unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/e387.dat").into());
    let f = parse_dat(&std::fs::read_to_string(&p).unwrap()).unwrap().normalized().repanel(160);
    let re: f64 = a[1].parse().unwrap();
    let al: Vec<f64> = (-2..=10).map(|k| k as f64).collect();
    let t = std::time::Instant::now();
    for r in solve_polar(&f, &al, &ViscousOptions::new(re)).into_iter().flatten() {
        println!("α={:>4} Cl={:.3} Cd={:.4} Cm={:+.3} xtr={:.3}/{:.3} conv={}", r.alpha_deg, r.cl, r.cd, r.cm, r.xtr_upper, r.xtr_lower, r.converged);
    }
    eprintln!("{:.1}s", t.elapsed().as_secs_f64());
}
