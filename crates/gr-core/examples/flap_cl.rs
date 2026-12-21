use gr_core::airfoil::{edit::flap, naca::{naca_with, ThicknessMode}, panel::PanelSolver};
fn main() {
    let a = naca_with("0012", 200, false, ThicknessMode::Vertical).unwrap();
    for d in [5.0, 10.0] {
        let f = flap(&a, 0.75, 0.5, d).unwrap().repanel(160);
        println!("δ={d} Cl={:.4}", PanelSolver::new(&f).unwrap().solve(0.0).cl);
    }
}
