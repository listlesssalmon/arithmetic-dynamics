//! Distinct-coordinate PTE configurations. Keep original coordinates for dynamics.
use crate::{
    Result,
    arithmetic::{Q, Z},
    generate,
    polynomial::pte,
    require,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pair {
    pub a: Vec<Q>,
    pub b: Vec<Q>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub parameter: Option<Q>,
}
impl Pair {
    pub fn verified(&self) -> Result<Q> {
        Ok(pte(&self.a, &self.b)?.1)
    }
    /// The two possible orders of the extreme points remove translation,
    /// positive scale and reflection. Sort the sides only for comparison.
    pub fn key(&self) -> Result<[Vec<Q>; 2]> {
        self.verified()?;
        let all = self.a.iter().chain(&self.b);
        let lo = all.clone().min().unwrap();
        let hi = all.max().unwrap();
        let normal = |x: &Q, y: &Q| {
            let mut sides = [&self.a, &self.b].map(|v| {
                let mut w: Vec<_> = v.iter().map(|t| &(t - x) / &(y - x)).collect();
                w.sort();
                w
            });
            sides.sort();
            sides
        };
        Ok(normal(lo, hi).min(normal(hi, lo)))
    }
}
pub fn known(n: usize) -> Result<Vec<Pair>> {
    let (a, b) = generate::pair(n)?;
    let mut rows = vec![Pair {
        a,
        b,
        source: format!("adyn-{n}"),
        parameter: None,
    }];
    // Coppersmith et al., arXiv:2304.11254, equations (3), (4), (6), (7).
    let extra: &[(&str, &[i64], &[i64])] = match n {
        9 => &[(
            "Letac-2",
            &[-174, -148, -132, -50, -8, 63, 119, 161, 169],
            &[],
        )],
        10 => &[(
            "BLP-2",
            &[103, 189, 366, 452, 515],
            &[18, 245, 331, 471, 508],
        )],
        12 => &[
            (
                "Broadhurst",
                &[257, 891, 1109, 1618, 1896, 2058],
                &[472, 639, 1294, 1514, 1947, 2037],
            ),
            (
                "CW",
                &[107, 622, 700, 1075, 1138, 1511],
                &[293, 413, 886, 953, 1180, 1510],
            ),
        ],
        _ => &[],
    };
    for &(name, x, y) in extra {
        let (a, b) = if y.is_empty() {
            (
                x.iter().copied().map(Q::from).collect(),
                x.iter().map(|v| Q::from(-v)).collect(),
            )
        } else {
            (signed(x), signed(y))
        };
        rows.push(Pair {
            a,
            b,
            source: format!("{name} arXiv:2304.11254"),
            parameter: None,
        });
    }
    for r in &rows {
        r.verified()?;
    }
    Ok(rows)
}
fn signed(v: &[i64]) -> Vec<Q> {
    v.iter().flat_map(|&x| [x.into(), (-x).into()]).collect()
}
pub fn has_family(n: usize) -> bool {
    matches!(n, 2..=8 | 10 | 12)
}
pub fn curve_family(n: usize) -> bool {
    matches!(n, 10 | 12)
}

/// Clear denominators jointly, then remove common content without translating
/// the coordinates. The affine key is only used for deduplication.
#[derive(Default)]
struct Generated {
    seen: BTreeSet<[Vec<Q>; 2]>,
    rows: Vec<Pair>,
}
impl Generated {
    fn insert(&mut self, n: usize, t: &Q, a: Vec<Q>, b: Vec<Q>, name: &str) -> Result<()> {
        require(a.len() == n && b.len() == n, "wrong PTE family size")?;
        let both = a.iter().chain(&b);
        if both.clone().collect::<BTreeSet<_>>().len() != 2 * n {
            return Ok(());
        }
        let den = both
            .clone()
            .fold(Z::from(1), |d, x| d.lcm(&x.denominator()));
        let integer = |x: &Q| &x.numerator() * &(&den / &x.denominator());
        let gcd = both.fold(Z::zero(), |g, x| g.gcd(&integer(x)));
        let primitive = |side: Vec<Q>| side.iter().map(|x| Q::from(&integer(x) / &gcd)).collect();
        let pair = Pair {
            a: primitive(a),
            b: primitive(b),
            source: name.into(),
            parameter: Some(t.clone()),
        };
        if self.seen.insert(pair.key()?) {
            self.rows.push(pair);
        }
        Ok(())
    }
}

/// The bound is a rational height for sizes 2 through 8 and the number
/// of successive quartic points for sizes 10 and 12.
pub fn family(n: usize, h: i64) -> Result<Vec<Pair>> {
    require(
        has_family(n),
        "implemented family sizes are 2 through 8, 10 and 12",
    )?;
    if curve_family(n) {
        return quartic(n, h);
    }
    require((1..=32).contains(&h), "parameter height must be 1..32")?;
    let mut generated = Generated::default();
    for t in crate::discovery::grid(h)? {
        let m = t.numerator().to_i64().unwrap();
        let k = t.denominator().to_i64().unwrap();
        let mut add = |a, b, name: &str| generated.insert(n, &t, a, b, name);
        if n == 2 {
            add(signed(&[k]), signed(&[m]), "opposite-pairs")?;
        } else if n == 3 {
            let a: Vec<Q> = vec![k.into(), m.into(), (-k - m).into()];
            let b = a.iter().map(|x| -x).collect();
            add(a, b, "zero-sum-triple")?;
        } else if n == 4 {
            // Rotate (1,2) by a rational unit complex number. Equal norms
            // give equal second moments and symmetry kills odd moments.
            let (a, b, d) = (k * k - m * m, 2 * m * k, k * k + m * m);
            add(
                signed(&[d, 2 * d]),
                signed(&[a - 2 * b, 2 * a + b]),
                "rational-rotation",
            )?;
        } else if n == 5 || n == 7 {
            // Borwein, Computational Excursions, ch. 11, F5 and F7.
            let (u, v, w) = (m * m, m * k, k * k);
            let roots = if n == 5 {
                vec![-2 * u, w, w - 2 * u, 2 * u - w + v, 2 * u - v - w]
            } else {
                vec![
                    -(-3 * u * k + k * w + u * m) * (u - v + w),
                    (m + k) * (m - k) * (u - 3 * v + w) * m,
                    (m - 2 * k) * (u + v - w) * v,
                    -(m - k) * (u - v - w) * (2 * m - k) * k,
                    -(m - k) * (-2 * u * v + u * u - u * w + w * w),
                    (u * u - 4 * u * v + u * w + 2 * v * w - w * w) * k,
                    (u * u - 4 * u * v + 5 * u * w - w * w) * m,
                ]
            };
            let a: Vec<Q> = roots.into_iter().map(Q::from).collect();
            let b = a.iter().map(|x| -x).collect();
            add(a, b, if n == 5 { "borwein-F5" } else { "gloden-F7" })?;
        } else if n == 6 {
            // search_septic_raise.py, homogenised with t=m/k.
            let d = k * k + m * k + m * m;
            let z = 16 * k + 17 * m;
            let x = 5 * d - k * z;
            let y = 6 * d - m * z;
            add(
                signed(&[5 * d, 6 * d, 11 * d]),
                signed(&[x, y, x + y]),
                "septic_raise",
            )?;
        } else {
            // search_pte8_raise.py. Bounds above keep homogeneous forms inside i64.
            let (u, v, w) = (m * m, m * k, k * k);
            add(
                signed(&[
                    5 * u + 9 * v + 10 * w,
                    u - 13 * v - 6 * w,
                    7 * u - 5 * v - 8 * w,
                    9 * u + 7 * v - 4 * w,
                ]),
                signed(&[
                    9 * u + 5 * v + 4 * w,
                    u + 15 * v + 8 * w,
                    5 * u - 7 * v - 10 * w,
                    7 * u + 5 * v - 6 * w,
                ]),
                "pte8-quadratic",
            )?;
            let (a, b, c, d, e) = (u * u, u * v, u * w, v * w, w * w);
            add(
                signed(&[
                    a + 6 * b - 32 * c - 158 * d + 279 * e,
                    4 * b + 28 * c + 4 * d - 420 * e,
                    a + 6 * b - 4 * c - 102 * d - 93 * e,
                    a - 50 * c - 56 * d + 393 * e,
                ]),
                signed(&[
                    a + 8 * b - 26 * c - 112 * d + 321 * e,
                    a + 2 * b - 16 * c + 46 * d + 63 * e,
                    4 * b - 4 * c - 60 * d + 348 * e,
                    a + 2 * b - 44 * c - 10 * d + 435 * e,
                ]),
                "pte8-quartic",
            )?;
        }
    }
    Ok(generated.rows)
}

/// Both constructions use a*x²*y² - b*(x²+y²) + c = 0.
/// Put v=(a*x²-b)y. Then v²=A*x⁴+B*x²+C. Intersect with the
/// parabola through (x,v) tangent at (1,w), w=3(a-b). Vieta's
/// formula gives the fourth intersection. Reflect v to iterate.
fn quartic(n: usize, steps: i64) -> Result<Vec<Pair>> {
    require((1..=12).contains(&steps), "curve steps must be 1..12")?;
    let (a, b, c, x0, y0, name) = if n == 10 {
        (1, 13, 121, "153/61", "-191/79", "letac-smyth")
    } else {
        (8, 17, 98, "-457/353", "981/223", "choudhry-wroblewski")
    };
    let mut x: Q = x0.parse()?;
    let denom = |x: &Q| &(&Q::from(a) * &x.pow(2)) - &Q::from(b);
    let mut v = &denom(&x) * &y0.parse::<Q>()?;
    let leading = Q::from(a * b);
    let w = Q::from(3 * (a - b));
    let slope = &Q::from(2 * a * b - b * b - a * c) / &w;
    let mut result = Generated::default();
    for step in 1..=steps {
        let d = denom(&x);
        require(!d.is_zero(), "undefined quartic coordinate")?;
        let y = &v / &d;
        require(
            &d * &y.pow(2) == &(&Q::from(b) * &x.pow(2)) - &Q::from(c),
            "invalid PTE quartic point",
        )?;
        let (left, right) = magnitudes(n, &x, &y);
        let signs = |side: Vec<Q>| side.into_iter().flat_map(|z| [-&z, z]).collect();
        result.insert(n, &step.into(), signs(left), signs(right), name)?;
        if step == steps {
            break;
        }
        let delta = &x - &Q::from(1);
        require(!delta.is_zero(), "quartic tangent point reached")?;
        let k = &(&(&v - &w) - &(&slope * &delta)) / &delta.pow(2);
        let divisor = &leading - &k.pow(2);
        require(!divisor.is_zero(), "quartic intersection at infinity")?;
        let twice = &Q::from(2) * &k;
        let sum = &(&twice * &(&slope - &twice)) / &divisor;
        x = &(&sum - &Q::from(2)) - &x;
        let delta = &x - &Q::from(1);
        v = -&(&(&w + &(&slope * &delta)) + &(&k * &delta.pow(2)));
    }
    Ok(result.rows)
}

/// Rows give coefficients of xy, x, y and 1 respectively.
/// Size 10 uses Borwein ch. 11, R1–R10 (x=n, y=m).
/// Size 12 uses Choudhry–Wroblewski (5) with z=1.
fn magnitudes(n: usize, x: &Q, y: &Q) -> (Vec<Q>, Vec<Q>) {
    let rows: &[[i64; 4]] = if n == 10 {
        &[
            [0, 4, 4, 0],
            [1, 1, 1, -11],
            [1, -1, -1, -11],
            [1, 3, -3, 11],
            [1, -3, 3, 11],
            [0, 4, -4, 0],
            [-1, 1, -1, -11],
            [-1, -1, 1, -11],
            [-1, 3, 3, 11],
            [-1, -3, -3, 11],
        ]
    } else {
        &[
            [2, 1, 2, -7],
            [2, -1, -2, -7],
            [2, -2, 1, 7],
            [2, 2, -1, 7],
            [0, 3, 5, 0],
            [0, 5, -3, 0],
            [2, 2, 1, -7],
            [2, -2, -1, -7],
            [2, -1, 2, 7],
            [2, 1, -2, 7],
            [0, 5, 3, 0],
            [0, 3, -5, 0],
        ]
    };
    let basis = [x * y, x.clone(), y.clone(), 1.into()];
    let mut left: Vec<_> = rows
        .iter()
        .map(|row| {
            row.iter()
                .zip(&basis)
                .fold(Q::from(0), |s, (&a, z)| &s + &(&Q::from(a) * z))
        })
        .collect();
    let right = left.split_off(n / 2);
    (left, right)
}
