//! Exact interval compression in the integer-valued polynomial lattice.
use crate::{
    data,
    exact::{Q, Z},
    math::{self, Result, require},
    search::{Run, combinations},
};

fn gram(basis: &[Vec<Z>]) -> (Vec<Vec<Q>>, Vec<Q>) {
    let mut orthogonal: Vec<Vec<Q>> = Vec::new();
    let mut norms = Vec::new();
    let mut weights = Vec::new();
    for v in basis {
        let mut residual: Vec<_> = v.iter().map(|x| Q::new(x.clone(), Z::from(1))).collect();
        let mut row = Vec::new();
        for (w, norm) in orthogonal.iter().zip(&norms) {
            let dot = residual
                .iter()
                .zip(w)
                .fold(Q::from(0), |s, (a, b)| &s + &(a * b));
            let mu = &dot / norm;
            for (a, b) in residual.iter_mut().zip(w) {
                *a = &*a - &(&mu * b);
            }
            row.push(mu);
        }
        norms.push(residual.iter().fold(Q::from(0), |s, a| &s + &(a * a)));
        orthogonal.push(residual);
        weights.push(row);
    }
    (weights, norms)
}

fn reduce(basis: &mut [Vec<Z>]) {
    let (mut mu, mut norms) = gram(basis);
    let delta: Q = "99/100".parse().unwrap();
    let mut k = 1;
    while k < basis.len() {
        for j in (0..k).rev() {
            let value = &mu[k][j];
            let (mut rounded, rem) = value.n.div_rem(&value.d);
            if rem.abs().mul_i(2) >= value.d {
                rounded = &rounded + &Z::from(i64::from(value.n.sign()));
            }
            if rounded.is_zero() {
                continue;
            }
            let (before, after) = basis.split_at_mut(k);
            for (a, b) in after[0].iter_mut().zip(&before[j]) {
                *a = &*a - &(&rounded * b);
            }
            let multiple = Q::new(rounded, Z::from(1));
            let (before, after) = mu.split_at_mut(k);
            for (a, b) in after[0][..j].iter_mut().zip(&before[j]) {
                *a = &*a - &(&multiple * b);
            }
            after[0][j] = &after[0][j] - &multiple;
        }
        if norms[k] >= &(&delta - &mu[k][k - 1].pow(2)) * &norms[k - 1] {
            k += 1;
        } else {
            basis.swap(k, k - 1);
            (mu, norms) = gram(basis);
            k = k.saturating_sub(1).max(1);
        }
    }
}

fn sparse_scan(
    columns: &[usize],
    multiplier: i64,
    values: &mut [i128],
    basis: &[Vec<i64>],
    visit: &mut impl FnMut(&[i128]) -> bool,
    first: bool,
) -> bool {
    let Some((&i, rest)) = columns.split_first() else {
        return visit(values);
    };
    let lower = if first { 1 } else { -multiplier };
    for c in (lower..=multiplier).filter(|&c| c != 0) {
        for (v, &a) in values.iter_mut().zip(&basis[i]) {
            *v += i128::from(a) * i128::from(c);
        }
        let keep_going = sparse_scan(rest, multiplier, values, basis, visit, false);
        for (v, &a) in values.iter_mut().zip(&basis[i]) {
            *v -= i128::from(a) * i128::from(c);
        }
        if !keep_going {
            return false;
        }
    }
    true
}

pub fn interval(run: &mut Run, n: usize, support: usize, multiplier: i64) -> Result<()> {
    let d = run.settings.degree;
    require(
        (2..=24).contains(&d)
            && n > d
            && n <= 64
            && (1..=6).contains(&support)
            && (1..=4).contains(&multiplier),
        "interval search requires 2 <= degree <= 24, degree < interval <= 64, support 1..6, multiplier 1..4",
    )?;
    let mut basis = vec![vec![Z::from(1); n]; d + 1];
    for j in 1..=d {
        for x in 0..n {
            basis[j][x] =
                &basis[j - 1][x].mul_i((x as i64 - j as i64 + 1).max(0)) / &Z::from(j as i64);
        }
    }
    let setup = std::time::Instant::now();
    reduce(&mut basis);
    println!(
        "setup mode=partial phase=lll elapsed_ms={} rank={}",
        setup.elapsed().as_millis(),
        basis.len()
    );
    let basis: Vec<Vec<i64>> = basis
        .into_iter()
        .filter(|v| v.iter().any(|x| *x != v[0]))
        .map(|v| {
            v.iter()
                .map(|x| {
                    x.to_i64()
                        .ok_or_else(|| "reduced lattice entry exceeds i64".to_owned())
                })
                .collect()
        })
        .collect::<Result<_>>()?;
    println!(
        "interval lattice degree={d} nodes={n} support={support} multiplier={multiplier} rank={}",
        basis.len()
    );
    let x: Vec<_> = (0..n as i64).map(Q::from).collect();
    let mut best_width = i128::MAX;
    let mut best_lower = 0;
    let mut error = None;
    let indices: Vec<_> = (0..basis.len()).collect();
    for size in 1..=support.min(basis.len()) {
        combinations(&indices, size, |which| {
            sparse_scan(
                which,
                multiplier,
                &mut vec![0; n],
                &basis,
                &mut |values| {
                    if run.stopped() {
                        return false;
                    }
                    if !run.step() {
                        return true;
                    }
                    let mut diffs = values.to_vec();
                    for _ in 0..d {
                        for i in 0..diffs.len() - 1 {
                            diffs[i] = diffs[i + 1] - diffs[i];
                        }
                        diffs.pop();
                    }
                    if diffs[0] == 0 {
                        return true;
                    }
                    let low = *values.iter().min().unwrap();
                    let width = values.iter().max().unwrap() - low;
                    if width < best_width {
                        best_width = width;
                        println!("interval best width={width} candidate={}", run.tried);
                    }
                    if width >= n as i128 {
                        return true;
                    }
                    let y: Vec<_> = values.iter().map(|v| Q::from((v - low) as i64)).collect();
                    let f =
                        math::interpolation(&x[..=d], &y[..=d]).expect("distinct interval nodes");
                    if math::degree(&f) != Some(d)
                        || x.iter().zip(&y).any(|(a, b)| math::eval(&f, a) != *b)
                    {
                        error = Some("interval verification failed".into());
                        return false;
                    }
                    if n + 1 > best_lower {
                        best_lower = n + 1;
                        println!(
                            "{{\"mode\":\"partial\",\"construction\":\"interval-lattice\",\"level\":4,\"degree\":{d},\"lower_bound\":{},\"interval_images\":{},\"coefficients\":{},\"verified\":true}}",
                            n + 1,
                            data::json_list(&y),
                            data::json_list(&f)
                        );
                    }
                    for shift in 0..(n as i64 - width as i64) {
                        for slope in [-1, 1] {
                            let offset = if slope < 0 {
                                shift + width as i64
                            } else {
                                shift
                            };
                            error = run
                                .check(&math::affine(&f, &slope.into(), &offset.into()))
                                .err();
                            if error.is_some() {
                                return false;
                            }
                        }
                    }
                    true
                },
                true,
            )
        });
        if run.stopped() || error.is_some() {
            break;
        }
    }
    if let Some(e) = error {
        return Err(e);
    }
    Ok(())
}
