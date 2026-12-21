//! Structural evidence on a completely enumerated rational graph.
use crate::{
    Result,
    arithmetic::Q,
    graph,
    polynomial::{Polynomial as P, pte},
    require, roots,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn analyse(f: &P, limit: usize, target: Option<Q>) -> Result<Value> {
    let g = graph::enumerate(f, limit)?;
    let d = f.derivative();
    let (critical, status) = roots::rational(&d, 100000);
    let mut rows = vec![];
    let mut fibres = BTreeMap::<Q, Vec<Q>>::new();
    let mut fixed = vec![];
    for (x, y) in g.points.iter().zip(&g.successors) {
        fibres.entry(y.clone()).or_default().push(x.clone());
        if x == y {
            fixed.push(x.clone())
        }
    }
    let mut components = vec![];
    for (i, c) in g.components.iter().enumerate() {
        let multiplier = c.cycle.iter().fold(Q::from(1), |m, x| &m * &d.eval(x));
        components.push(
            json!({"cycle":c.cycle,"multiplier":multiplier,"size":c.cycle.len()+c.tails.len()}),
        );
        for (x, m) in c
            .cycle
            .iter()
            .map(|x| (x, 0))
            .chain(c.tails.iter().map(|path| (&path[0], path.len())))
        {
            rows.push(json!({"point":x,"image":f.eval(x),"preperiod":m,"period":c.cycle.len(),"component":i,"indegree":fibres.get(x).map_or(0,Vec::len),"critical":d.eval(x).is_zero()}));
        }
    }
    let mut levels = vec![];
    let mut pairs = vec![];
    for (y, a) in &fibres {
        let (q, r) = f.sub(&P::new(vec![y.clone()])).div_rem(&P::roots_poly(a))?;
        require(r == P::zero(), "invalid fibre factorisation")?;
        levels.push(
            json!({"image":y,"roots":a,"cofactor":q.coefficients(),"defect":f.degree()-a.len()}),
        );
        if a.len() == f.degree() {
            for (z, b) in &fibres {
                if z > y && b.len() == a.len() {
                    let (_, k) = pte(a, b)?;
                    pairs.push(json!({"a":a,"b":b,"k":k,"source":f.to_string()}));
                }
            }
        }
    }
    let mut backwards = vec![];
    if let Some(y) = target {
        require(g.points.contains(&y), "target must be rational preperiodic")?;
        let mut seen = std::collections::BTreeSet::from([y.clone()]);
        let mut level = vec![y];
        while !level.is_empty() {
            let next = level
                .iter()
                .filter_map(|v| fibres.get(v))
                .flatten()
                .filter(|v| seen.insert((*v).clone()))
                .cloned()
                .collect();
            backwards.push(level);
            level = next;
        }
    }
    let n = f.degree();
    let centre = -&(&f.coefficients()[n - 1] / &(f.leading() * &Q::from(n as i64)));
    let centred = f.conjugate(&1.into(), &(-&centre))?;
    let parity = if centred
        .coefficients()
        .iter()
        .skip(1)
        .step_by(2)
        .all(Q::is_zero)
    {
        "even"
    } else if centred.coefficients().iter().step_by(2).all(Q::is_zero) {
        "odd"
    } else {
        "neither"
    };
    let (q, r) = f.sub(&P::x()).div_rem(&P::roots_poly(&fixed))?;
    require(r == P::zero(), "invalid fixed point factorisation")?;
    let factors = decompositions(f)
        .into_iter()
        .map(|(g, h)| json!({"outer":g.coefficients(),"inner":h.coefficients()}))
        .collect::<Vec<_>>();
    Ok(
        json!({"decompositions":factors,"polynomial":f.to_string(),"complete":true,"finite_count":g.points.len(),"projective_count":g.points.len()+1,"points":rows,"finite_components":components,"fibres":levels,"pte":pairs,"fixed":fixed,"fixed_cofactor":q.coefficients(),"critical_points":critical,"critical_status":status,"centre":centre,"centred_parity":parity,"backward_layers":backwards}),
    )
}

/// For f=g(h), normalise h to be monic with constant zero. At depth j
/// below the leading term (j < deg h), only the leading power of h
/// contributes and its new coefficient occurs linearly. Recover g by
/// successive subtraction, accepting only exact compositions.
pub fn decompositions(f: &P) -> Vec<(P, P)> {
    let n = f.degree();
    let mut out = vec![];
    for k in 2..=n / 2 {
        if n % k != 0 {
            continue;
        }
        let m = n / k;
        let mut h = P::x().pow(k);
        let divisor = f.leading() * &Q::from(m as i64);
        for j in 1..k {
            let power = h.pow(m);
            let a = &(&f.coefficients()[n - j] - &(&power.coefficients()[n - j] * f.leading()))
                / &divisor;
            h = h.add(&P::x().pow(k - j).scale(&a));
        }
        let mut r = f.clone();
        let mut coeff = vec![Q::from(0); m + 1];
        for i in (0..=m).rev() {
            if r.degree() == k * i {
                coeff[i] = r.leading().clone();
                r = r.sub(&h.pow(i).scale(&coeff[i]));
            }
        }
        let g = P::new(coeff);
        if r == P::zero() && g.compose(&h) == *f {
            out.push((g, h));
        }
    }
    out
}
