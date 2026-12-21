use gr_core::airfoil::{io::parse_dat, panel::PanelSolver};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let ps = PanelSolver::new(&f).unwrap();
    for m in [0.0, 0.3, 0.5, 0.6] {
        for al in [0.0, 2.0, 4.0] {
            let s = ps.solve_mach(al, m);
            println!("M={m} α={al} Cl={:.4} Cm={:.4}", s.cl, s.cm);
        }
    }
}
