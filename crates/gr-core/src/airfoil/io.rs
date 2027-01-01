//! Profil koordinat dosyaları (.dat): Selig ve Lednicer biçimleri.

use super::{Airfoil, GeometryError};

fn numbers(line: &str) -> Option<(f64, f64)> {
    // Koordinat satırı tam iki sayıdır; başka satırlar (parametre, başlık) atlanır.
    // Fortran üssü (1.0D-03) de kabul edilir.
    let mut it = line.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty());
    let num = |t: &str| t.replace(['D', 'd'], "E").parse::<f64>().ok().filter(|v| v.is_finite());
    let a = num(it.next()?)?;
    let b = num(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    Some((a, b))
}

/// Biçimi otomatik tanır. Lednicer: ikinci satır nokta sayıları (ör. "61. 61.")
/// ve iki yüzey ayrı ayrı hücum kenarından firar kenarına yazılır.
pub fn parse_dat(text: &str) -> Result<Airfoil, GeometryError> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return Err(GeometryError::Parse("empty file".into()));
    }
    let (name, body) = match numbers(lines[0]) {
        Some(_) => (String::from("Unnamed"), &lines[..]),
        None => (lines[0].to_string(), &lines[1..]),
    };
    let pts: Vec<(f64, f64)> = body.iter().filter_map(|l| numbers(l)).collect();
    if pts.is_empty() {
        return Err(GeometryError::Parse("no coordinates".into()));
    }
    let (n0, n1) = pts[0];
    let lednicer = n0 > 1.5 && n1 > 1.5 && n0.fract() == 0.0 && n1.fract() == 0.0;
    if lednicer {
        let nu = n0 as usize;
        let nl = n1 as usize;
        let rest = &pts[1..];
        // Çok büyük sayılar usize'ı taşırabilir
        let want = nu.saturating_add(nl);
        if rest.len() < want {
            return Err(GeometryError::Parse(format!("Lednicer: expected {want} points, found {}", rest.len())));
        }
        let upper = &rest[..nu];
        let lower = &rest[nu..nu + nl];
        let mut x = Vec::new();
        let mut y = Vec::new();
        for &(a, b) in upper.iter().rev() {
            x.push(a);
            y.push(b);
        }
        // Alt yüzeyin ilk noktası hücum kenarı tekrarıysa atla
        let skip = usize::from(upper[0] == lower[0]);
        for &(a, b) in &lower[skip..] {
            x.push(a);
            y.push(b);
        }
        Airfoil::new(name, x, y)
    } else {
        let (x, y): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
        Airfoil::new(name, x, y)
    }
}

/// Selig biçiminde yazar (XFOIL ve XFLR5 ile uyumlu).
pub fn to_selig(a: &Airfoil) -> String {
    let mut s = format!("{}\n", a.name);
    for i in 0..a.len() {
        s.push_str(&format!("{:>12.7} {:>12.7}\n", a.x[i], a.y[i]));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airfoil::naca::naca;

    #[test]
    fn selig_roundtrip() {
        let a = naca("2412", 60, false).unwrap();
        let b = parse_dat(&to_selig(&a)).unwrap();
        assert_eq!(b.name, "NACA 2412");
        assert_eq!(a.len(), b.len());
        for i in 0..a.len() {
            assert!((a.x[i] - b.x[i]).abs() < 1e-7 && (a.y[i] - b.y[i]).abs() < 1e-7);
        }
    }

    #[test]
    fn lednicer_matches_selig() {
        let a = naca("2412", 40, false).unwrap();
        let le = 40; // üst yüzey 0..=40, alt 40..=80
        let mut txt = String::from("NACA 2412 Lednicer\n41. 41.\n\n");
        for i in (0..=le).rev() {
            txt.push_str(&format!("{} {}\n", a.x[i], a.y[i]));
        }
        txt.push('\n');
        for i in le..a.len() {
            txt.push_str(&format!("{} {}\n", a.x[i], a.y[i]));
        }
        let b = parse_dat(&txt).unwrap();
        assert_eq!(a.len(), b.len());
        for i in 0..a.len() {
            assert!((a.x[i] - b.x[i]).abs() < 1e-12 && (a.y[i] - b.y[i]).abs() < 1e-12);
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_dat("").is_err());
        assert!(parse_dat("hello\nworld\n").is_err());
    }
}
