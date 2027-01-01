//! Profil koordinat dosyaları (.dat): Selig ve Lednicer biçimleri.

use super::{Airfoil, GeometryError};

fn numbers(line: &str) -> Option<(f64, f64)> {
    // Koordinat satırı iki sayıdır; üçüncü sütun yalnız z = 0 ise kabul edilir.
    // Başka satırlar (parametre, başlık) atlanır. Fortran üssü (1.0D-03) ve
    // ondalık virgül ("0,95 0,012" ya da "0,95;0,012") de okunur.
    let comma_decimal = !line.contains('.') && line.split(|c: char| c.is_whitespace() || c == ';').filter(|t| !t.is_empty()).all(|t| t.matches(',').count() == 1 && !t.starts_with(',') && !t.ends_with(','))
        && line.split(|c: char| c.is_whitespace() || c == ';').filter(|t| !t.is_empty()).count() >= 2;
    let owned = if comma_decimal { line.replace(',', ".") } else { line.replace(',', " ") };
    let mut it = owned.split(|c: char| c.is_whitespace() || c == ';').filter(|t| !t.is_empty());
    let num = |t: &str| t.replace(['D', 'd'], "E").parse::<f64>().ok().filter(|v| v.is_finite());
    let a = num(it.next()?)?;
    let b = num(it.next()?)?;
    if it.next().is_some_and(|t| num(t) != Some(0.0)) || it.next().is_some() {
        return None;
    }
    Some((a, b))
}

/// Lednicer sayı satırı; ardından yazı gelebilir ("41. 41. UPPER LOWER")
fn counts(line: &str) -> Option<(f64, f64)> {
    let mut it = line.split_whitespace();
    let (a, b) = (it.next()?.parse::<f64>().ok()?, it.next()?.parse::<f64>().ok()?);
    (it.all(|t| t.parse::<f64>().is_err()) && a > 1.5 && b > 1.5 && a.fract() == 0.0 && b.fract() == 0.0).then_some((a, b))
}

/// Kapalı eğrinin alanı; sıfıra yakınsa noktalar bir profil çevresi değildir
fn outline(a: Airfoil) -> Result<Airfoil, GeometryError> {
    let n = a.len();
    let area: f64 = (0..n).map(|i| a.x[i] * a.y[(i + 1) % n] - a.x[(i + 1) % n] * a.y[i]).sum::<f64>() / 2.0;
    let (lo, hi) = a.x.iter().fold((f64::MAX, f64::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    if area.abs() < 1e-3 * (hi - lo).powi(2) {
        return Err(GeometryError::Parse("points do not enclose an airfoil".into()));
    }
    Ok(a)
}

/// Biçimi otomatik tanır. Lednicer: ikinci satır nokta sayıları (ör. "61. 61.")
/// ve iki yüzey ayrı ayrı hücum kenarından firar kenarına yazılır.
pub fn parse_dat(text: &str) -> Result<Airfoil, GeometryError> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return Err(GeometryError::Parse("empty file".into()));
    }
    let (name, body) = match numbers(lines[0]) {
        Some(_) => (String::from("Unnamed"), &lines[..]),
        None => (lines[0].to_string(), &lines[1..]),
    };
    let head = body.first().and_then(|l| counts(l));
    let pts: Vec<(f64, f64)> = head.into_iter().chain(body.iter().skip(usize::from(head.is_some())).filter_map(|l| numbers(l))).collect();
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
        Airfoil::new(name, x, y).and_then(outline)
    } else {
        let (x, y): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
        Airfoil::new(name, x, y).and_then(outline)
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
    fn accepts_common_variants() {
        let a = naca("2412", 40, false).unwrap();
        let plain = to_selig(&a);
        for v in [plain.replace('.', ","), plain.replace('\n', "\r"), plain.replace('\n', " 0.0\n").replacen(" 0.0", "", 1)] {
            let b = parse_dat(&v).unwrap();
            assert_eq!(a.len(), b.len());
            assert!((a.y[10] - b.y[10]).abs() < 1e-6);
        }
        let le = 40;
        let mut txt = String::from("X\n41. 41. UPPER LOWER\n");
        for i in (0..=le).rev().chain(le..a.len()) {
            txt.push_str(&format!("{} {}\n", a.x[i], a.y[i]));
        }
        assert_eq!(parse_dat(&txt).unwrap().len(), a.len());
    }

    #[test]
    fn rejects_points_that_are_not_an_outline() {
        let flat: String = (0..40).map(|i| format!("{} 0.0\n", ((i as f64 / 39.0) * 2.0 - 1.0).abs())).collect();
        assert!(parse_dat(&flat).is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_dat("").is_err());
        assert!(parse_dat("hello\nworld\n").is_err());
    }
}
