// Üst yüzeyde verilen x'lere en yakın istasyonlarda sınır tabakası değerleri
use gr_core::airfoil::{io::parse_dat, viscous::{solve_viscous, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let mut o = ViscousOptions::new(1e6);
    o.cffac = 1.0.into();
    let r = solve_viscous(&f, a[2].parse().unwrap(), &o).unwrap();
    println!("Cd={:.5} Cdf={:.5}", r.cd, r.cdf);
    // bağımsız: her yüzeyde ∫ Cf·ue² dx (yamuk), x yönünde (α=0)
    let mut tot = 0.0;
    for s in [&r.upper, &r.lower] {
        let mut part = 0.0;
        for i in 1..s.x.len() {
            let f = |j: usize| s.cf[j] * s.ue[j] * s.ue[j];
            part += 0.5 * (f(i) + f(i - 1)) * (s.x[i] - s.x[i - 1]);
        }
        println!("  yüzey ∫ = {part:.5}");
        tot += part;
    }
    println!("  bağımsız Cdf = {tot:.5}");
    for xs in &a[3..] {
        let x: f64 = xs.parse().unwrap();
        let s = &r.upper;
        let i = (0..s.x.len()).min_by(|&p, &q| (s.x[p] - x).abs().partial_cmp(&(s.x[q] - x).abs()).unwrap()).unwrap();
        println!("ΓR üst x={:.5} Ue={:.5} δ*={:.6} θ={:.6} Cf·Ue²={:.6} H={:.4}", s.x[i], s.ue[i], s.dstar[i], s.theta[i], s.cf[i] * s.ue[i] * s.ue[i], s.hk[i]);
    }
}
