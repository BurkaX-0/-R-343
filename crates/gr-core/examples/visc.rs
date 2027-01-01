// Kullanım: cargo run --release --example visc -- dosya.dat Re cffac a1 a2 ...
use gr_core::airfoil::{io::parse_dat, viscous::{solve_viscous, ViscousOptions}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = (if let Some(id) = a[1].strip_prefix("lib:") { gr_core::airfoil::db::get(id).unwrap().airfoil() } else { parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap() }).normalized().repanel(160);
    let mut o = ViscousOptions::new(a[2].parse().unwrap());
    o.cffac = a[3].parse::<f64>().unwrap().into();
    for al in &a[4..] {
        let t = std::time::Instant::now();
        match solve_viscous(&f, al.parse().unwrap(), &o) {
            Ok(r) => println!("α={al:>5} Cl={:.4} Cd={:.5} Cdp={:.5} Cm={:.4} xtrU={:.4} xtrL={:.4} conv={} it={} ({:.2}s)",
                r.cl, r.cd, r.cdp, r.cm, r.xtr_upper, r.xtr_lower, r.converged, r.iterations, t.elapsed().as_secs_f64()),
            Err(e) => println!("α={al} hata {e:?}"),
        }
    }
}
