use gr_core::airfoil::{io::parse_dat, viscous::{solve_polar, ViscousOptions}};
use gr_core::bl::closure::{CFFAC_CALIBRATED, CFFAC_XFOIL};
fn main() {
    let f = parse_dat(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/e387.dat")).unwrap()).unwrap().normalized().repanel(160);
    for re in [2e5, 3e5] {
        for (nm, c) in [("kalibre", CFFAC_CALIBRATED), ("XFOIL m.", CFFAC_XFOIL)] {
            let mut o = ViscousOptions::new(re);
            o.cffac = c;
            for r in solve_polar(&f, &[0.0, 4.0], &o).into_iter().flatten() {
                println!("ΓR {nm} Re={re:.0e} α={} Cl={:.3} Cd={:.4} Cm={:.3} conv={}", r.alpha_deg, r.cl, r.cd, r.cm, r.converged);
            }
        }
    }
}
