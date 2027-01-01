// Kullanım: cargo run --release --example vpolar -- dosya.dat Re cffac a1 a2 ...
use gr_core::airfoil::{io::parse_dat, viscous::{solve_polar, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = (if let Some(id) = a[1].strip_prefix("lib:") { gr_core::airfoil::db::get(id).unwrap().airfoil() } else { parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap() }); let np: usize = std::env::var("NP").ok().and_then(|v| v.parse().ok()).unwrap_or(160); let f = if np == 0 { f } else { f.normalized().repanel(np) };
    let mut o = ViscousOptions::new(a[2].parse().unwrap());
    o.cffac = a[3].parse::<f64>().unwrap().into();
    if let Ok(v) = std::env::var("MACH") { o.mach = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("XTR") { let t: f64 = v.parse().unwrap(); o.xtr_upper = t; o.xtr_lower = t; }
    let al: Vec<f64> = a[4..].iter().map(|s| s.parse().unwrap()).collect();
    let t = std::time::Instant::now();
    for r in solve_polar(&f, &al, &o) {
        match r {
            Ok(r) => println!("α={:>5} Cl={:.4} Cd={:.5} Cm={:.4} xtrU={:.4} xtrL={:.4} conv={} it={}", r.alpha_deg, r.cl, r.cd, r.cm, r.xtr_upper, r.xtr_lower, r.converged, r.iterations),
            Err(e) => println!("hata {e:?}"),
        }
    }
    eprintln!("toplam {:.1}s", t.elapsed().as_secs_f64());
}
