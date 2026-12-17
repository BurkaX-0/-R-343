//! Doğal kübik spline (yay uzunluğu parametresine göre).

#[derive(Debug, Clone)]
pub struct Spline {
    s: Vec<f64>,
    y: Vec<f64>,
    m: Vec<f64>, // ikinci türevler
}

impl Spline {
    /// `s` kesin artan olmalı, en az 2 nokta.
    pub fn new(s: &[f64], y: &[f64]) -> Self {
        let n = s.len();
        assert!(n >= 2 && n == y.len());
        let mut m = vec![0.0; n];
        if n > 2 {
            // Thomas algoritması, doğal uç koşulları (m0 = mn = 0)
            let mut c = vec![0.0; n];
            let mut d = vec![0.0; n];
            for i in 1..n - 1 {
                let h0 = s[i] - s[i - 1];
                let h1 = s[i + 1] - s[i];
                let a = h0;
                let b = 2.0 * (h0 + h1);
                let cc = h1;
                let r = 6.0 * ((y[i + 1] - y[i]) / h1 - (y[i] - y[i - 1]) / h0);
                let denom = b - a * c[i - 1];
                c[i] = cc / denom;
                d[i] = (r - a * d[i - 1]) / denom;
            }
            for i in (1..n - 1).rev() {
                m[i] = d[i] - c[i] * m[i + 1];
            }
        }
        Spline { s: s.to_vec(), y: y.to_vec(), m }
    }

    fn seg(&self, t: f64) -> usize {
        let n = self.s.len();
        match self.s.binary_search_by(|v| v.partial_cmp(&t).unwrap()) {
            Ok(i) => i.min(n - 2),
            Err(i) => i.saturating_sub(1).min(n - 2),
        }
    }

    /// Değer ve birinci türev
    pub fn eval(&self, t: f64) -> (f64, f64) {
        let i = self.seg(t);
        let h = self.s[i + 1] - self.s[i];
        let a = (self.s[i + 1] - t) / h;
        let b = (t - self.s[i]) / h;
        let (m0, m1) = (self.m[i], self.m[i + 1]);
        let v = a * self.y[i] + b * self.y[i + 1] + ((a * a * a - a) * m0 + (b * b * b - b) * m1) * h * h / 6.0;
        let d = (self.y[i + 1] - self.y[i]) / h + ((1.0 - 3.0 * a * a) * m0 + (3.0 * b * b - 1.0) * m1) * h / 6.0;
        (v, d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reproduces_cubic_interior_closely() {
        let s: Vec<f64> = (0..=200).map(|i| i as f64 / 200.0).collect();
        let y: Vec<f64> = s.iter().map(|t| (3.0 * t).sin()).collect();
        let sp = Spline::new(&s, &y);
        for k in 1..50 {
            let t = 0.1 + 0.8 * k as f64 / 50.0;
            let (v, d) = sp.eval(t);
            assert!((v - (3.0 * t).sin()).abs() < 1e-7);
            assert!((d - 3.0 * (3.0 * t).cos()).abs() < 1e-4);
        }
    }
}
