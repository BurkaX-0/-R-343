// Kullanım: cargo run --example solve_dat -- dosya.dat -4 3 10
use gr_core::airfoil::{io::parse_dat, panel::PanelSolver};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let s = PanelSolver::new(&f).unwrap();
    for al in &a[2..] {
        let r = s.solve(al.parse().unwrap());
        println!("α={al:>5}  Cl={:.4}  Cm={:.4}", r.cl, r.cm);
    }
}
