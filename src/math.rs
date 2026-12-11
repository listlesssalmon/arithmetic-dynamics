use crate::exact::{Q, Z};
use std::collections::BTreeSet;

pub type Result<T> = std::result::Result<T, String>;
pub type Poly = Vec<Q>;

pub fn require(condition: bool, message: impl Into<String>) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}
pub fn rationals(list: &str) -> Result<Vec<Q>> {
    list.split(',')
        .map(|x| {
            let x = x.trim();
            require(
                !x.is_empty(),
                "empty entry in comma-separated rational list",
            )?;
            x.parse()
        })
        .collect()
}
pub fn distinct(points: &[Q]) -> bool {
    points.iter().collect::<BTreeSet<_>>().len() == points.len()
}
pub fn invariant_set(f: &[Q], points: &[Q]) -> bool {
    let set: BTreeSet<_> = points.iter().collect();
    !set.is_empty() && set.len() == points.len() && points.iter().all(|x| set.contains(&eval(f, x)))
}
pub fn degree(p: &[Q]) -> Option<usize> {
    p.iter().rposition(|a| !a.is_zero())
}

pub fn eval(p: &[Q], x: &Q) -> Q {
    p.iter().rev().fold(0.into(), |v, a| &(&v * x) + a)
}
pub fn mul_linear(p: &[Q], c: &Q) -> Poly {
    let mut out = vec![Q::from(0); p.len() + 1];
    for (i, a) in p.iter().enumerate() {
        out[i] = &out[i] + &(c * a);
        out[i + 1] = &out[i + 1] + a;
    }
    out
}
pub fn roots(points: &[Q]) -> Poly {
    points
        .iter()
        .fold(vec![1.into()], |p, x| mul_linear(&p, &-x))
}
pub fn affine(p: &[Q], slope: &Q, offset: &Q) -> Poly {
    let mut out: Poly = p.iter().map(|c| c * slope).collect();
    out[0] = &out[0] + offset;
    out
}
pub fn subtract(p: &[Q], q: &[Q]) -> Poly {
    let zero = Q::from(0);
    (0..p.len().max(q.len()))
        .map(|i| p.get(i).unwrap_or(&zero) - q.get(i).unwrap_or(&zero))
        .collect()
}
pub fn div_monic(p: &[Q], q: &[Q]) -> Result<(Poly, Poly)> {
    require(
        q.len() > 1 && q.last() == Some(&Q::from(1)),
        "divisor must be monic and nonconstant",
    )?;
    let mut r = p.to_vec();
    let mut h = vec![0.into(); p.len().saturating_sub(q.len() - 1)];
    for i in (0..h.len()).rev() {
        let c = r[i + q.len() - 1].clone();
        for (j, a) in q.iter().enumerate() {
            r[i + j] = &r[i + j] - &(&c * a);
        }
        h[i] = c;
    }
    r.truncate(q.len() - 1);
    Ok((h, r))
}
pub fn powers(points: &[Q], count: usize) -> Poly {
    (1..=count)
        .map(|k| points.iter().fold(Q::from(0), |s, x| &s + &x.pow(k)))
        .collect()
}
pub fn pte(a: &[Q], b: &[Q]) -> Result<(Poly, Q)> {
    require(
        a.len() >= 2
            && a.len() == b.len()
            && distinct(a)
            && distinct(b)
            && a.iter().all(|x| !b.contains(x)),
        "invalid or overlapping PTE sets",
    )?;
    let p = roots(a);
    let diff = subtract(&p, &roots(b));
    require(
        degree(&diff) == Some(0) && powers(a, a.len() - 1) == powers(b, b.len() - 1),
        "power sums differ",
    )?;
    Ok((p, diff[0].clone()))
}
pub fn interpolation(x: &[Q], y: &[Q]) -> Result<Poly> {
    require(
        x.len() == y.len() && !x.is_empty() && distinct(x),
        "invalid interpolation nodes",
    )?;
    let mut dd = y.to_vec();
    for k in 1..x.len() {
        for i in (k..x.len()).rev() {
            dd[i] = &(&dd[i] - &dd[i - 1]) / &(&x[i] - &x[i - k]);
        }
    }
    let mut p = vec![dd[x.len() - 1].clone()];
    for k in (0..x.len() - 1).rev() {
        p = mul_linear(&p, &-&x[k]);
        p[0] = &p[0] + &dd[k];
    }
    p.truncate(degree(&p).unwrap_or(0) + 1);
    Ok(p)
}
pub fn weights(x: &[Q]) -> Vec<Q> {
    x.iter()
        .enumerate()
        .map(|(i, a)| {
            let den = x
                .iter()
                .enumerate()
                .filter(|(j, _)| i != *j)
                .fold(Q::from(1), |s, (_, b)| &s * &(a - b));
            &Q::from(1) / &den
        })
        .collect()
}
pub fn moment_rows(x: &[Q], n: usize) -> Vec<Vec<Q>> {
    let w = weights(x);
    (0..n)
        .map(|k| x.iter().zip(&w).map(|(a, b)| &a.pow(k) * b).collect())
        .collect()
}
pub fn dot(a: &[Q], b: &[Q]) -> Q {
    a.iter().zip(b).fold(0.into(), |s, (a, b)| &s + &(a * b))
}
pub fn clear(p: &[Q]) -> (Vec<Z>, Z) {
    let d = p.iter().fold(Z::from(1), |d, v| d.lcm(&v.d));
    (p.iter().map(|v| &v.n * &(&d / &v.d)).collect(), d)
}
pub fn reduced_integer_row(row: &[Q]) -> Vec<Z> {
    let (a, _) = clear(row);
    let g = a.iter().fold(Z::zero(), |g, v| g.gcd(v));
    if g.is_zero() {
        a
    } else {
        a.iter().map(|v| v / &g).collect()
    }
}

pub fn conjugate_at(f: &[Q], g: &[Q], s: &Q, t: &Q) -> bool {
    if s.is_zero() || degree(f) != degree(g) {
        return false;
    }
    let Some(deg) = degree(f) else {
        return false;
    };
    (0..=deg)
        .map(|k| Q::from(k as i64))
        .all(|x| eval(g, &(&(s * &x) + t)) == &(s * &eval(f, &x)) + t)
}

pub fn lift_at(
    p: &[Q],
    k: &Q,
    a: &[Q],
    b: &[Q],
    t: &Q,
    extra: Option<(&Q, &Q)>,
) -> Result<(Poly, Vec<Q>)> {
    require(
        degree(p) == Some(a.len())
            && a.len() >= 2
            && !b.is_empty()
            && distinct(a)
            && distinct(b)
            && !k.is_zero()
            && a.iter().all(|x| eval(p, x).is_zero())
            && b.iter().all(|x| eval(p, x) == *k),
        "invalid lift fibres",
    )?;
    require(
        !a.contains(t) && !b.contains(t),
        "lift target is already prescribed or lies at the second level",
    )?;
    let mut f = mul_linear(&affine(p, &(&Q::from(-1) / k), &0.into()), &-t);
    f[1] = &f[1] + &1.into();
    let mut points = a.to_vec();
    points.extend_from_slice(b);
    points.push(t.clone());
    if let Some((u, root)) = extra {
        require(
            !points.contains(u) && a.contains(root) && eval(&f, u) == *root,
            "invalid extra preimage",
        )?;
        points.push(u.clone());
    }
    require(
        degree(&f) == Some(a.len() + 1)
            && a.iter().all(|x| eval(&f, x) == *x)
            && eval(&f, t) == *t
            && b.iter().all(|x| eval(&f, x) == *t),
        "lift dynamics failed",
    )?;
    Ok((f, points))
}
pub fn lift_parameter(p: &[Q], k: &Q, u: &Q, root: &Q) -> Result<Q> {
    let value = eval(p, u);
    require(
        !value.is_zero() && value != *k && !k.is_zero(),
        "exceptional preimage",
    )?;
    Ok(u + &(&(k * &(root - u)) / &value))
}
