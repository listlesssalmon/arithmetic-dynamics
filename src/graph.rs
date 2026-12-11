use crate::{
    exact::{Q, Z},
    math::{self, Poly, Result, require},
};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Graph {
    pub points: Vec<Q>,
    pub period: usize,
    pub tail: usize,
    pub grid: usize,
    pub radius: i64,
}
impl Graph {
    pub fn count(&self) -> usize {
        self.points.len() + 1
    }
}

fn binom(n: usize, k: usize) -> Z {
    let mut c = Z::from(1);
    for j in 0..k {
        c = &c.mul_i((n - j) as i64) / &Z::from(j as i64 + 1);
    }
    c
}
pub fn escape(p: &[Q], radius: i64, growth: &Q) -> bool {
    let Some(n) = math::degree(p) else {
        return false;
    };
    if n < 2 || radius <= 0 || *growth <= Q::from(1) {
        return false;
    }
    for s in [-1i64, 1] {
        let sign = p[n].n.sign() as i64 * if s < 0 && n % 2 != 0 { -1 } else { 1 };
        for j in 0..=n {
            let mut c = Q::from(0);
            for (i, a) in p.iter().enumerate().take(n + 1).skip(j) {
                let factor = binom(i, j);
                let factor = &factor * &Z::from(radius).pow(i - j);
                let factor = factor.mul_i(sign * if s < 0 && i % 2 != 0 { -1 } else { 1 });
                c = &c + &(a * &Q::new(factor, Z::from(1)));
            }
            if j == 0 {
                c = &c - &(growth * &radius.into());
            }
            if j == 1 {
                c = &c - growth;
            }
            if c.n.sign() < 0 {
                return false;
            }
        }
    }
    true
}
pub fn auto_radius(p: &[Q]) -> Result<i64> {
    let n = math::degree(p).ok_or("zero polynomial")?;
    require(n >= 2, "degree must be at least two")?;
    let (a, d) = math::clear(p);
    let mut r = 2i64;
    loop {
        let x = Z::from(r);
        let rhs = a[..n]
            .iter()
            .rev()
            .fold(Z::zero(), |sum, a| &(&sum * &x) + &a.abs());
        if &a[n].abs() * &x.pow(n) >= &rhs + &d.mul_i(r).mul_i(2) {
            return Ok(r);
        }
        r = r
            .checked_mul(2)
            .ok_or("escape radius exceeds index range")?;
    }
}

fn valuation(x: &Z, p: i64) -> usize {
    let mut n = x.clone();
    let p = Z::from(p);
    let mut k = 0;
    while !n.is_zero() && (&n % &p).is_zero() {
        n = &n / &p;
        k += 1;
    }
    k
}

/// The manuscript grid always works. When its modulus is small enough to factor,
/// remove denominator prime powers for which the leading term already dominates.
fn grid_modulus(a: &[Z], d: &Z, refine: bool) -> Result<i64> {
    let n = a.len() - 1;
    let leading = a[n]
        .abs()
        .to_i64()
        .ok_or("grid modulus exceeds index range")?;
    if !refine || leading > 1_000_000_000_000 {
        return Ok(leading);
    }
    let mut modulus = 1i64;
    let mut remaining = leading;
    let mut p = 2i64;
    while remaining > 1 {
        if p > remaining / p {
            p = remaining;
        }
        if remaining % p == 0 {
            let mut v = 0usize;
            while remaining % p == 0 {
                v += 1;
                remaining /= p;
            }
            let mut k = (v.saturating_sub(valuation(d, p))) / (n - 1);
            for (i, c) in a[..n].iter().enumerate().filter(|(_, c)| !c.is_zero()) {
                k = k.max(v.saturating_sub(valuation(c, p)) / (n - i));
            }
            for _ in 0..k {
                modulus *= p;
            } // divisor of leading
        }
        p += if p == 2 { 1 } else { 2 };
    }
    Ok(modulus)
}
pub fn enumerate(p: &Poly, radius: Option<(i64, Q)>, cap: usize, refine: bool) -> Result<Graph> {
    let n = math::degree(p).ok_or("zero polynomial")?;
    require(n >= 2, "degree must be at least two")?;
    let r = match radius {
        Some((r, c)) => {
            require(escape(p, r, &c), "invalid escape certificate")?;
            r
        }
        None => auto_radius(p)?,
    };
    let (a, d) = math::clear(&p[..=n]);
    let q = grid_modulus(&a, &d, refine)?;
    let b = r.checked_mul(q).ok_or("grid bound overflow")?;
    let size = b
        .checked_mul(2)
        .and_then(|n| n.checked_sub(1))
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("grid size overflow")?;
    require(
        size <= cap,
        format!("grid has {size} points above budget {cap}"),
    )?;
    let qz = Z::from(q);
    let terms: Vec<_> = a
        .iter()
        .enumerate()
        .map(|(i, a)| a * &qz.pow(n - i))
        .collect();
    let den = &d * &qz.pow(n - 1);
    let min = 1 - b;
    let index = |x: i64| usize::try_from(x - min).expect("grid index validated");
    let mut edges = vec![None; size];
    // Use checked i128 only when a global Horner magnitude bound fits.
    let fast = terms
        .iter()
        .rev()
        .fold(Z::zero(), |val, c| &val.mul_i(b) + &c.abs())
        <= "170141183460469231731687303715884105727"
            .parse::<Z>()
            .unwrap();
    let decode = |x: i64| (x >= min && x < b).then(|| index(x));
    if fast
        && den
            <= "170141183460469231731687303715884105727"
                .parse::<Z>()
                .unwrap()
    {
        let terms: Vec<i128> = terms
            .iter()
            .map(|a| a.to_string().parse().unwrap())
            .collect();
        let den: i128 = den.to_string().parse().unwrap();
        for (i, k) in (min..b).enumerate() {
            let value = terms.iter().rev().fold(0i128, |v, a| v * i128::from(k) + a);
            if value % den == 0 {
                edges[i] = i64::try_from(value / den).ok().and_then(decode);
            }
        }
    } else {
        for (i, k) in (min..b).enumerate() {
            let value = terms.iter().rev().fold(Z::zero(), |mut value, term| {
                value.mul_add_i(k, term);
                value
            });
            let (y, rem) = value.div_rem(&den);
            if rem.is_zero() {
                edges[i] = y.to_i64().and_then(decode);
            }
        }
    }
    let kept = classify(&edges);
    let mut period = 1;
    let mut tail = 0;
    let points = kept
        .into_iter()
        .enumerate()
        .filter_map(|(i, meta)| {
            meta.map(|(p, t)| {
                period = period.max(p);
                tail = tail.max(t);
                Q::new(Z::from(min + i as i64), qz.clone())
            })
        })
        .collect();
    Ok(Graph {
        points,
        period,
        tail,
        grid: size,
        radius: r,
    })
}

pub fn classify(edges: &[Option<usize>]) -> Vec<Option<(usize, usize)>> {
    let mut states = vec![None; edges.len()];
    let mut seen = vec![usize::MAX; edges.len()];
    let mut position = vec![0; edges.len()];
    for start in 0..edges.len() {
        if states[start].is_some() {
            continue;
        }
        let mut trail = Vec::new();
        let mut next = Some(start);
        loop {
            let known = match next {
                None => Some(None),
                Some(x) if states[x].is_some() => states[x],
                Some(x) if seen[x] == start => {
                    let cycle = trail.len() - position[x];
                    for y in trail.drain(position[x]..) {
                        states[y] = Some(Some((cycle, 0)));
                    }
                    Some(Some((cycle, 0)))
                }
                Some(x) => {
                    seen[x] = start;
                    position[x] = trail.len();
                    trail.push(x);
                    next = edges[x];
                    None
                }
            };
            if let Some(mut meta) = known {
                for x in trail.into_iter().rev() {
                    meta = meta.map(|(p, t)| (p, t + 1));
                    states[x] = Some(meta);
                }
                break;
            }
        }
    }
    states.into_iter().map(Option::flatten).collect()
}
pub fn layers(p: &Poly, input: &[Q]) -> BTreeMap<Q, Vec<Q>> {
    let mut out = BTreeMap::<Q, Vec<Q>>::new();
    for x in input {
        out.entry(math::eval(p, x)).or_default().push(x.clone());
    }
    out
}
