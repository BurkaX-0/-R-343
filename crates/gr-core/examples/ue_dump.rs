// Viskozsuz ue/V ve geometri, verilen düğüm aralığında
use gr_core::airfoil::{io::parse_dat, panel::PanelSolver};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = parse_dat(&std::fs::read_to_string(&a[1]).unwrap()).unwrap().normalized().repanel(160);
    let s = PanelSolver::new(&f).unwrap().solve(a[2].parse().unwrap());
    let (i0, i1): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    for i in i0..=i1 {
        let ue = (1.0 - s.cp[i]).max(0.0).sqrt();
        println!("{i:3} x={:.5} y={:+.5} cp={:+.4} |ue|={:.4} gam={:+.4}", f.x[i], f.y[i], s.cp[i], ue, s.gamma[i]);
    }
}
