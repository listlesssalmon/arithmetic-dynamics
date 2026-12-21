use crate::{
    Result,
    arithmetic::{Q, Z},
    polynomial::Polynomial,
    require,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize)]
pub struct Component {
    pub cycle: Vec<Q>,
    pub tails: Vec<Vec<Q>>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Graph {
    pub points: Vec<Q>,
    pub successors: Vec<Q>,
    pub components: Vec<Component>,
    pub max_period: usize,
    pub max_tail: usize,
    pub grid_size: usize,
    pub denominator_bound: i64,
    pub escape_radius: i64,
    pub complete: bool,
}
fn valuation(x: &Z, p: i64) -> usize {
    let (mut n, p, mut k) = (x.clone(), Z::from(p), 0);
    while !n.is_zero() && (&n % &p).is_zero() {
        n = &n / &p;
        k += 1
    }
    k
}
fn modulus(a: &[Z], d: &Z) -> Result<i64> {
    let n = a.len() - 1;
    let leading = a[n]
        .abs()
        .to_i64()
        .ok_or("denominator modulus exceeds i64")?;
    if leading > 1_000_000_000_000 {
        return Ok(leading);
    }
    let (mut m, mut rem, mut p) = (1, leading, 2);
    while rem > 1 {
        if p > rem / p {
            p = rem
        }
        if rem % p == 0 {
            let mut v: usize = 0;
            while rem % p == 0 {
                v += 1;
                rem /= p
            }
            let mut k = v.saturating_sub(valuation(d, p)) / (n - 1);
            for (i, c) in a[..n].iter().enumerate().filter(|(_, x)| !x.is_zero()) {
                k = k.max(v.saturating_sub(valuation(c, p)) / (n - i))
            }
            for _ in 0..k {
                m *= p
            }
        }
        p += if p == 2 { 1 } else { 2 }
    }
    Ok(m)
}
pub fn auto_radius(f: &Polynomial) -> Result<i64> {
    require(f.degree() >= 2, "degree must be at least two")?;
    let (a, d) = f.clear();
    let n = f.degree();
    let mut r = 2i64;
    loop {
        let x = Z::from(r);
        let rhs = a[..n]
            .iter()
            .rev()
            .fold(Z::zero(), |s, a| &(&s * &x) + &a.abs());
        if &a[n].abs() * &x.pow(n) >= &rhs + &d.mul_i(r).mul_i(2) {
            return Ok(r);
        }
        r = r.checked_mul(2).ok_or("escape radius exceeds i64")?
    }
}
fn binom(n: usize, k: usize) -> Z {
    let mut c = Z::from(1);
    for j in 0..k {
        c = &c.mul_i((n - j) as i64) / &Z::from(j as i64 + 1)
    }
    c
}
pub fn escape_certificate(f: &Polynomial, radius: i64, growth: &Q) -> bool {
    let n = f.degree();
    if n < 2 || radius <= 0 || *growth <= Q::from(1) {
        return false;
    }
    for s in [-1i64, 1] {
        let sign = f.leading().sign() as i64 * if s < 0 && n % 2 != 0 { -1 } else { 1 };
        for j in 0..=n {
            let mut c = Q::from(0);
            for (i, a) in f.coefficients().iter().enumerate().take(n + 1).skip(j) {
                let factor = &binom(i, j) * &Z::from(radius).pow(i - j);
                let factor = factor.mul_i(sign * if s < 0 && i % 2 != 0 { -1 } else { 1 });
                c = &c + &(a * &Q::from(factor));
            }
            if j == 0 {
                c = &c - &(growth * &Q::from(radius))
            }
            if j == 1 {
                c = &c - growth
            }
            if c.sign() < 0 {
                return false;
            }
        }
    }
    true
}
pub fn escapes(f: &Polynomial, x: &Q, r: i64) -> bool {
    x.abs() >= Q::from(r) && f.eval(x).abs() > x.abs()
}
pub fn enumerate(f: &Polynomial, cap: usize) -> Result<Graph> {
    enumerate_with_radius(f, cap, None)
}
pub fn enumerate_with_radius(
    f: &Polynomial,
    cap: usize,
    radius: Option<(i64, Q)>,
) -> Result<Graph> {
    require(f.degree() >= 2, "points requires degree at least two")?;
    let r = if let Some((r, g)) = radius {
        require(
            escape_certificate(f, r, &g),
            "supplied radius/growth is not a valid escape certificate",
        )?;
        r
    } else {
        auto_radius(f)?
    };
    let (a, d) = f.clear();
    let q = modulus(&a, &d)?;
    let b = r.checked_mul(q).ok_or("grid bound overflow")?;
    let size = usize::try_from(2 * i128::from(b) - 1).map_err(|_| "grid size overflow")?;
    require(
        size <= cap,
        format!(
            "certified grid has {size} points, above limit {cap}; no incomplete graph was returned"
        ),
    )?;
    let qz = Z::from(q);
    let n = f.degree();
    let terms: Vec<_> = a
        .iter()
        .enumerate()
        .map(|(i, a)| a * &qz.pow(n - i))
        .collect();
    let den = &d * &qz.pow(n - 1);
    let min = 1 - b;
    let mut edges = vec![None; size];
    let fast = fits_native(&terms, &den, b);
    if fast {
        let terms: Vec<i128> = terms
            .iter()
            .map(|x| x.to_string().parse().unwrap())
            .collect();
        let den: i128 = den.to_string().parse().unwrap();
        for (i, k) in (min..b).enumerate() {
            // `fast` proves this Horner bound fits i128 throughout the grid.
            // Wrapping operations thus have ordinary integer semantics here,
            // without redundant overflow branches in the hot loop.
            let value = native_horner(&terms, k);
            if value % den == 0 {
                let y = value / den;
                if y >= i128::from(min) && y < i128::from(b) {
                    edges[i] = Some((y as i64 - min) as usize);
                }
            }
        }
    } else {
        for (i, k) in (min..b).enumerate() {
            let value = terms.iter().rev().fold(Z::zero(), |mut v, a| {
                v.mul_add_i(k, a);
                v
            });
            let (y, rem) = value.div_rem(&den);
            if rem.is_zero() {
                if let Some(y) = y.to_i64() {
                    if y >= min && y < b {
                        edges[i] = Some((y - min) as usize)
                    }
                }
            }
        }
    }
    let meta = classify(&edges);
    let mut pts = Vec::new();
    let mut succ = Vec::new();
    let (mut mp, mut mt) = (1, 0);
    for (i, m) in meta.iter().enumerate() {
        if let Some((p, t)) = m {
            mp = mp.max(*p);
            mt = mt.max(*t);
            pts.push(Q::new(Z::from(min + i as i64), qz.clone()));
            let j = edges[i].unwrap();
            succ.push(Q::new(Z::from(min + j as i64), qz.clone()));
        }
    }
    let components = components(&pts, &succ);
    Ok(Graph {
        points: pts,
        successors: succ,
        components,
        max_period: mp,
        max_tail: mt,
        grid_size: size,
        denominator_bound: q,
        escape_radius: r,
        complete: true,
    })
}
fn fits_native(terms: &[Z], den: &Z, b: i64) -> bool {
    let i128_max: Z = "170141183460469231731687303715884105727".parse().unwrap();
    terms
        .iter()
        .rev()
        .fold(Z::zero(), |v, c| &v.mul_i(b) + &c.abs())
        <= i128_max
        && *den <= i128_max
}
fn native_horner(terms: &[i128], k: i64) -> i128 {
    terms
        .iter()
        .rev()
        .fold(0i128, |v, a| v.wrapping_mul(i128::from(k)).wrapping_add(*a))
}
fn classify(e: &[Option<usize>]) -> Vec<Option<(usize, usize)>> {
    let mut states = vec![None; e.len()];
    let (mut seen, mut pos) = (vec![usize::MAX; e.len()], vec![0; e.len()]);
    for start in 0..e.len() {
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
                    let c = trail.len() - pos[x];
                    for y in trail.drain(pos[x]..) {
                        states[y] = Some(Some((c, 0)))
                    }
                    Some(Some((c, 0)))
                }
                Some(x) => {
                    seen[x] = start;
                    pos[x] = trail.len();
                    trail.push(x);
                    next = e[x];
                    None
                }
            };
            if let Some(mut m) = known {
                for x in trail.into_iter().rev() {
                    m = m.map(|(p, t)| (p, t + 1));
                    states[x] = Some(m)
                }
                break;
            }
        }
    }
    states.into_iter().map(Option::flatten).collect()
}
pub(crate) fn components(p: &[Q], s: &[Q]) -> Vec<Component> {
    let map: BTreeMap<_, _> = p.iter().cloned().zip(s.iter().cloned()).collect();
    let mut cycles = Vec::<Vec<Q>>::new();
    let mut used = BTreeSet::new();
    for x in p {
        if used.contains(x) {
            continue;
        }
        let (mut path, mut where_) = (Vec::new(), BTreeMap::new());
        let mut y = x.clone();
        while !where_.contains_key(&y) && !used.contains(&y) {
            where_.insert(y.clone(), path.len());
            path.push(y.clone());
            y = map[&y].clone()
        }
        if let Some(&i) = where_.get(&y) {
            let c = path[i..].to_vec();
            for z in &c {
                used.insert(z.clone());
            }
            cycles.push(c)
        }
    }
    cycles
        .into_iter()
        .map(|cycle| {
            let cs: BTreeSet<_> = cycle.iter().cloned().collect();
            let mut tails = Vec::new();
            for x in p {
                if cs.contains(x) {
                    continue;
                }
                let (mut q, mut y) = (vec![x.clone()], map[x].clone());
                while !cs.contains(&y) && q.len() <= p.len() {
                    q.push(y.clone());
                    y = map[&y].clone()
                }
                if cs.contains(&y) {
                    tails.push(q)
                }
            }
            Component { cycle, tails }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    #[test]
    fn quadratic() {
        let f = parse::polynomial("x^2-29/16").unwrap();
        let g = enumerate(&f, 10000).unwrap();
        assert!(g.complete);
        assert_eq!(g.points.len() + 1, 9);
    }
}
#[cfg(test)]
mod native_boundary {
    use super::*;
    #[test]
    fn horner_prefixes_agree_at_signed_boundary() {
        let max = i128::MAX;
        let terms = [-1, -(max / 2)];
        let zs: Vec<Z> = terms
            .iter()
            .map(|v| v.to_string().parse().unwrap())
            .collect();
        assert!(fits_native(&zs, &1.into(), 2));
        for x in -2..=2 {
            for i in 0..terms.len() {
                let exact = zs[i..].iter().rev().fold(Z::zero(), |v, a| &v.mul_i(x) + a);
                assert_eq!(native_horner(&terms[i..], x).to_string(), exact.to_string());
            }
        }
        let mut unsafe_terms = zs;
        unsafe_terms[0] = (-2).into();
        assert!(!fits_native(&unsafe_terms, &1.into(), 2));
        assert!(!fits_native(
            &[1.into()],
            &(&Z::from(2).pow(127) + &1.into()),
            2
        ));
    }
}
