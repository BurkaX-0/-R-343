// E387: NASA TM-4062 (McGhee ve ark.) Tablo B1'den yaklaşık değerlerle karşılaştırma
use gr_core::airfoil::{io::parse_dat, viscous::{solve_polar, ViscousOptions}};
use gr_core::bl::closure::{CFFAC_CALIBRATED, CFFAC_XFOIL};
fn main() {
    let f = parse_dat(&std::fs::read_to_string("crates/gr-core/tests/data/e387p.dat").unwrap()).unwrap();
    // (Re, α, cl_exp, cd_exp) — kaynaktaki "≈" değerler
    let exp = [(2e5, 0.0, 0.35, 0.0105), (2e5, 4.0, 0.79, 0.0133), (3e5, 0.0, 0.35, 0.0089), (3e5, 4.0, 0.79, 0.0109)];
    for (nm, c) in [("kalibre", CFFAC_CALIBRATED), ("XFOIL m.", CFFAC_XFOIL)] {
        for re in [2e5, 3e5] {
            let mut o = ViscousOptions::new(re);
            o.cffac = c;
            let al = [-1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
            let all = solve_polar(&f, &al, &o);
            let rs = [&all[1], &all[5]];
            for (r, e) in rs.iter().zip(exp.iter().filter(|e| e.0 == re)) {
                let r = r.as_ref().unwrap();
                println!("{nm} Re={re:.0e} α={}: Cl {:.3} (deney ≈{:.2}, {:+.0}%)  Cd {:.4} (deney ≈{:.4}, {:+.0}%)", e.1, r.cl, e.2, 100.0 * (r.cl / e.2 - 1.0), r.cd, e.3, 100.0 * (r.cd / e.3 - 1.0));
            }
        }
    }
}
