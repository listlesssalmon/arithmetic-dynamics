use crate::{
    Result,
    arithmetic::{Q, Z},
    require,
};
use std::{collections::BTreeSet, fmt};
pub type Coefficients = Vec<Q>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Polynomial {
    c: Coefficients,
}
impl Polynomial {
    pub fn new(mut c: Coefficients) -> Self {
        while c.len() > 1 && c.last().is_some_and(Q::is_zero) {
            c.pop();
        }
        if c.is_empty() {
            c.push(0.into())
        }
        Self { c }
    }
    pub fn zero() -> Self {
        Self::new(vec![0.into()])
    }
    pub fn one() -> Self {
        Self::new(vec![1.into()])
    }
    pub fn x() -> Self {
        Self::new(vec![0.into(), 1.into()])
    }
    pub fn coefficients(&self) -> &[Q] {
        &self.c
    }
    pub fn degree(&self) -> usize {
        self.c.len() - 1
    }
    pub fn leading(&self) -> &Q {
        self.c.last().unwrap()
    }
    pub fn eval(&self, x: &Q) -> Q {
        self.c.iter().rev().fold(0.into(), |v, a| &(&v * x) + a)
    }
    pub fn derivative(&self) -> Self {
        if self.degree() == 0 {
            return Self::zero();
        }
        Self::new(
            self.c
                .iter()
                .enumerate()
                .skip(1)
                .map(|(i, a)| a * &Q::from(i as i64))
                .collect(),
        )
    }
    pub fn add(&self, b: &Self) -> Self {
        let z = Q::from(0);
        Self::new(
            (0..self.c.len().max(b.c.len()))
                .map(|i| self.c.get(i).unwrap_or(&z) + b.c.get(i).unwrap_or(&z))
                .collect(),
        )
    }
    pub fn sub(&self, b: &Self) -> Self {
        let z = Q::from(0);
        Self::new(
            (0..self.c.len().max(b.c.len()))
                .map(|i| self.c.get(i).unwrap_or(&z) - b.c.get(i).unwrap_or(&z))
                .collect(),
        )
    }
    pub fn scale(&self, a: &Q) -> Self {
        Self::new(self.c.iter().map(|x| x * a).collect())
    }
    pub fn mul(&self, b: &Self) -> Self {
        let mut c = vec![Q::from(0); self.degree() + b.degree() + 1];
        for (i, a) in self.c.iter().enumerate() {
            for (j, d) in b.c.iter().enumerate() {
                c[i + j] = &c[i + j] + &(a * d)
            }
        }
        Self::new(c)
    }
    pub fn pow(&self, mut n: usize) -> Self {
        let (mut a, mut r) = (self.clone(), Self::one());
        while n > 0 {
            if n % 2 == 1 {
                r = r.mul(&a)
            }
            n /= 2;
            if n > 0 {
                a = a.mul(&a)
            }
        }
        r
    }
    pub fn compose(&self, g: &Self) -> Self {
        self.c.iter().rev().fold(Self::zero(), |p, a| {
            p.mul(g).add(&Self::new(vec![a.clone()]))
        })
    }
    pub fn div_rem(&self, d: &Self) -> Result<(Self, Self)> {
        require(!d.leading().is_zero(), "division by zero polynomial")?;
        if self.degree() < d.degree() {
            return Ok((Self::zero(), self.clone()));
        }
        let mut r = self.clone();
        let mut q = vec![Q::from(0); self.degree() - d.degree() + 1];
        while r.degree() >= d.degree() && !r.leading().is_zero() {
            let k = r.degree() - d.degree();
            let a = r.leading() / d.leading();
            q[k] = a.clone();
            let mut term = vec![Q::from(0); k];
            term.extend(d.scale(&a).c);
            r = r.sub(&Self::new(term));
        }
        Ok((Self::new(q), r))
    }
    pub fn interpolate(x: &[Q], y: &[Q]) -> Result<Self> {
        require(
            !x.is_empty() && x.len() == y.len(),
            "interpolation needs equally many nonempty inputs and outputs",
        )?;
        require(
            x.iter().collect::<BTreeSet<_>>().len() == x.len(),
            "interpolation inputs must be distinct",
        )?;
        let mut dd = y.to_vec();
        for k in 1..x.len() {
            for i in (k..x.len()).rev() {
                dd[i] = &(&dd[i] - &dd[i - 1]) / &(&x[i] - &x[i - k]);
            }
        }
        let mut p = Self::new(vec![dd[x.len() - 1].clone()]);
        for k in (0..x.len() - 1).rev() {
            p = p.mul(&Self::new(vec![-&x[k], 1.into()]));
            p.c[0] = &p.c[0] + &dd[k];
        }
        Ok(Self::new(p.c))
    }
    pub fn roots_poly(points: &[Q]) -> Self {
        points
            .iter()
            .fold(Self::one(), |p, x| p.mul(&Self::new(vec![-x, 1.into()])))
    }
    pub fn conjugate(&self, s: &Q, t: &Q) -> Result<Self> {
        require(!s.is_zero(), "affine slope must be nonzero")?;
        let inner = Self::new(vec![-&(t / s), &Q::from(1) / s]);
        Ok(self
            .compose(&inner)
            .scale(s)
            .add(&Self::new(vec![t.clone()])))
    }
    pub fn affine_conjugacy(&self, g: &Self) -> Result<Option<(Q, Q)>> {
        require(
            self.degree() == g.degree(),
            "polynomials have different degrees",
        )?;
        let d = self.degree();
        if d < 2 {
            return Err("affine conjugacy is implemented for degree at least two".into());
        }
        let ratio = self.leading() / g.leading();
        let Some(root) = ratio.exact_nth_root(d - 1) else {
            return Ok(None);
        };
        let mut candidates = vec![root.clone()];
        if (d - 1) % 2 == 0 && !root.is_zero() {
            candidates.push(-&root)
        }
        for s in candidates {
            let af = self.c.get(d - 1).cloned().unwrap_or(0.into());
            let ag = g.c.get(d - 1).cloned().unwrap_or(0.into());
            let cf = -&(&af / &(&Q::from(d as i64) * self.leading()));
            let cg = -&(&ag / &(&Q::from(d as i64) * g.leading()));
            let t = &cg - &(&s * &cf);
            if self.conjugate(&s, &t)? == *g {
                return Ok(Some((s, t)));
            }
        }
        Ok(None)
    }
    pub fn clear(&self) -> (Vec<Z>, Z) {
        let d = self
            .c
            .iter()
            .fold(Z::from(1), |d, q| d.lcm(&q.denominator()));
        (
            self.c
                .iter()
                .map(|q| &q.numerator() * &(&d / &q.denominator()))
                .collect(),
            d,
        )
    }
}
impl fmt::Display for Polynomial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.c.iter().all(Q::is_zero) {
            return write!(f, "0");
        }
        let (integers, denominator) = self.clear();
        let nonzero = integers.iter().filter(|a| !a.is_zero()).count();
        let common = denominator != Z::from(1) && nonzero > 1;
        let terms: Vec<_> = if common {
            integers
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, a)| !a.is_zero())
                .map(|(i, a)| integer_term(i, a))
                .collect()
        } else {
            self.c
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, a)| !a.is_zero())
                .map(|(i, a)| rational_term(i, a))
                .collect()
        };
        if common {
            write!(f, "(")?;
        }
        for (i, (neg, t)) in terms.into_iter().enumerate() {
            if i == 0 {
                if neg {
                    write!(f, "-")?
                }
            } else {
                write!(f, "{}", if neg { " - " } else { " + " })?
            }
            write!(f, "{t}")?
        }
        if common {
            write!(f, ")/{denominator}")?;
        }
        Ok(())
    }
}

fn integer_term(power: usize, coefficient: &Z) -> (bool, String) {
    let neg = coefficient.sign() < 0;
    let abs = coefficient.abs();
    let body = match power {
        0 => abs.to_string(),
        1 if abs == Z::from(1) => "x".into(),
        1 => format!("{abs}*x"),
        _ if abs == Z::from(1) => format!("x^{power}"),
        _ => format!("{abs}*x^{power}"),
    };
    (neg, body)
}

fn rational_term(power: usize, coefficient: &Q) -> (bool, String) {
    let neg = coefficient.sign() < 0;
    let abs = coefficient.abs();
    let body = match power {
        0 => abs.to_string(),
        1 if abs == Q::from(1) => "x".into(),
        1 => format!("{abs}*x"),
        _ if abs == Q::from(1) => format!("x^{power}"),
        _ => format!("{abs}*x^{power}"),
    };
    (neg, body)
}

#[cfg(test)]
mod display_tests {
    use crate::parse;
    #[test]
    fn common_denominator_round_trip() {
        let p = parse::polynomial("(x^5-125*x^3+3004*x)/720").unwrap();
        assert_eq!(p.to_string(), "(x^5 - 125*x^3 + 3004*x)/720");
        assert_eq!(parse::polynomial(&p.to_string()).unwrap(), p);
    }
}

pub fn pte(a: &[Q], b: &[Q]) -> Result<(Polynomial, Q)> {
    require(
        a.len() >= 2 && a.len() == b.len(),
        "PTE sets must have the same size, at least two",
    )?;
    let sa: BTreeSet<_> = a.iter().collect();
    let sb: BTreeSet<_> = b.iter().collect();
    require(
        sa.len() == a.len() && sb.len() == b.len() && sa.is_disjoint(&sb),
        "PTE sets must be distinct and disjoint",
    )?;
    for k in 1..a.len() {
        let x = a.iter().fold(Q::from(0), |s, v| &s + &v.pow(k));
        let y = b.iter().fold(Q::from(0), |s, v| &s + &v.pow(k));
        require(x == y, format!("power sums differ at exponent {k}"))?
    }
    let p = Polynomial::roots_poly(a);
    let diff = p.sub(&Polynomial::roots_poly(b));
    require(
        diff.degree() == 0 && !diff.c[0].is_zero(),
        "root polynomials do not differ by a nonzero constant",
    )?;
    Ok((p, diff.c[0].clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations() {
        let p = Polynomial::new(vec![1.into(), 2.into(), 3.into()]);
        assert_eq!(p.derivative().to_string(), "6*x + 2");
        assert_eq!(p.eval(&2.into()), 17.into());
        let (q, r) = p.mul(&Polynomial::x()).div_rem(&Polynomial::x()).unwrap();
        assert_eq!(q, p);
        assert_eq!(r, Polynomial::zero());
    }
}
