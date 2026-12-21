use crate::{arithmetic::Q, polynomial::Polynomial};
use std::collections::BTreeSet;
fn divisors(n: i64, cap: usize) -> Vec<i64> {
    let n = n.abs();
    if n == 0 {
        return vec![0];
    }
    let mut v = Vec::new();
    let mut i = 1;
    while i <= n / i && i <= cap as i64 {
        if n % i == 0 {
            v.push(i);
            if i != n / i {
                v.push(n / i)
            }
        }
        i += 1
    }
    v
}
pub fn rational(p: &Polynomial, cap: usize) -> (Vec<Q>, &'static str) {
    let (a, _) = p.clear();
    let Some(first) = a.iter().position(|x| !x.is_zero()) else {
        return (vec![], "identically zero (all rationals)");
    };
    let mut out = BTreeSet::new();
    if first > 0 {
        out.insert(Q::from(0));
    }
    let bound = (cap as i64).saturating_mul(cap as i64);
    let small = |i: usize| {
        a[i].to_i64()
            .and_then(i64::checked_abs)
            .filter(|v| *v <= bound)
    };
    let (Some(lead), Some(con)) = (small(a.len() - 1), small(first)) else {
        return (
            out.into_iter().collect(),
            "incomplete (divisor bound exceeded)",
        );
    };
    let den = divisors(lead, cap);
    for n in divisors(con, cap) {
        for &d in &den {
            if d == 0 {
                continue;
            }
            for s in [-1, 1] {
                let q = Q::new((s * n).into(), d.into());
                if p.eval(&q).is_zero() {
                    out.insert(q);
                }
            }
        }
    }
    (out.into_iter().collect(), "complete")
}
