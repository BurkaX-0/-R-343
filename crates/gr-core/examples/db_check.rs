//! Bir klasördeki tüm .dat dosyalarını ayrıştırır, hatalıları listeler.
use gr_core::airfoil::io::parse_dat;
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let (mut ok, mut bad) = (0, vec![]);
    let mut ents: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "dat")).collect();
    ents.sort();
    for p in ents {
        if std::env::var("V").is_ok() { eprintln!("{}", p.display()) }
        let raw = std::fs::read(&p).unwrap();
        let t = String::from_utf8_lossy(&raw);
        match parse_dat(&t) {
            Ok(a) => {
                let n = a.normalized();
                let sp = n.section_props();
                let rep = n.repanel(160);
                if !rep.x.iter().chain(rep.y.iter()).all(|v| v.is_finite()) || !(sp.max_thickness > 0.0 && sp.max_thickness < 0.6) {
                    bad.push(format!("{} şüpheli t={:.3}", p.file_name().unwrap().to_string_lossy(), sp.max_thickness));
                } else {
                    let ps = gr_core::airfoil::panel::PanelSolver::new(&rep).unwrap();
                    let (s0, s5) = (ps.solve(0.0), ps.solve(5.0));
                    let slope = (s5.cl - s0.cl) / 5.0f64.to_radians() / (2.0 * std::f64::consts::PI);
                    // İnce profil kuramı: eğim ≈ 2π(1 + 0.77 t/c); makul aralık dışı → geometri sorunu
                    let expect = 1.0 + 0.77 * sp.max_thickness;
                    if !(s0.cl.is_finite() && (slope / expect - 1.0).abs() < 0.12 && s0.cl.abs() < 2.0) {
                        bad.push(format!("{} eğim/2π={slope:.3} (beklenen {expect:.3}) cl0={:.3} t={:.3}", p.file_name().unwrap().to_string_lossy(), s0.cl, sp.max_thickness));
                    } else { ok += 1 }
                }
            }
            Err(e) => bad.push(format!("{} : {e:?}", p.file_name().unwrap().to_string_lossy())),
        }
    }
    println!("ok {ok}, sorunlu {}", bad.len());
    for b in bad.iter().take(60) { println!("{b}") }
}
