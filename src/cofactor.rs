use crate::{Result, arithmetic::Q, collection::Shared, polynomial::Polynomial, require};
use std::collections::BTreeSet;

pub struct Family {
    marked: Polynomial,
    image: Q,
    anchors: Vec<(Q, Q)>,
}
impl Family {
    pub fn new(roots: &[Q], image: Q, inputs: &[Q]) -> Result<Self> {
        let signed: BTreeSet<_> = roots.iter().flat_map(|x| [x.clone(), -x]).collect();
        require(
            !roots.is_empty() && signed.len() == roots.len() * 2,
            "marked magnitudes must be nonzero and distinct up to sign",
        )?;
        let marked = Polynomial::roots_poly(&signed.into_iter().collect::<Vec<_>>());
        let mut anchors = vec![];
        for x in inputs {
            let q = marked.eval(x);
            require(!q.is_zero(), "anchor in marked fibre")?;
            require(
                !anchors.iter().any(|(t, _)| *t == x * x),
                "duplicate squared input",
            )?;
            anchors.push((x * x, q));
        }
        require(!anchors.is_empty(), "missing anchors")?;
        Ok(Self {
            marked,
            image,
            anchors,
        })
    }
    pub fn reconstruct(&self, outputs: &[Q]) -> Result<Polynomial> {
        require(
            outputs.len() == self.anchors.len(),
            "one output per anchor required",
        )?;
        let (xs, ys): (Vec<_>, Vec<_>) = self
            .anchors
            .iter()
            .zip(outputs)
            .map(|((t, q), y)| (t.clone(), &(y - &self.image) / q))
            .unzip();
        Polynomial::interpolate(&xs, &ys)
    }
    /// Interpolate y/Q and 1/Q separately. Their top coefficients must
    /// cancel in (y-c)/Q for a cofactor one degree below full interpolation.
    pub fn infer_image(roots: &[Q], inputs: &[Q], outputs: &[Q]) -> Result<(Self, Polynomial)> {
        require(
            inputs.len() >= 2,
            "need at least two arrows to infer the image",
        )?;
        let mut family = Self::new(roots, 0.into(), inputs)?;
        let values = family.reconstruct(outputs)?;
        let weights = family.reconstruct(&vec![1.into(); inputs.len()])?;
        let top = inputs.len() - 1;
        if weights.degree() != top {
            return Err(if values.degree() == top {
                "inconsistent arrows"
            } else {
                "underdetermined common image"
            }
            .into());
        }
        family.image = values
            .coefficients()
            .get(top)
            .map_or_else(|| 0.into(), |v| v / weights.leading());
        let s = family.reconstruct(outputs)?;
        require(
            s.degree() + 1 == top && s != Polynomial::zero(),
            "cofactor degree dropped",
        )?;
        Ok((family, s))
    }
    pub fn image(&self) -> &Q {
        &self.image
    }
    pub fn expand(&self, s: &Polynomial) -> Polynomial {
        self.marked
            .mul(&s.compose(&Polynomial::x().pow(2)))
            .add(&Polynomial::new(vec![self.image.clone()]))
    }
    // For a linear S, the three values (y_i-c)/Q_i are collinear in t_i.
    // Cyclic differences annihilate both the constant and linear terms.
    fn image_weights(&self) -> Result<[Q; 3]> {
        let a = &self.anchors;
        let w: [Q; 3] = std::array::from_fn(|i| &(&a[(i + 1) % 3].0 - &a[(i + 2) % 3].0) / &a[i].1);
        let sum = &(&w[0] + &w[1]) + &w[2];
        require(
            !sum.is_zero(),
            "common image is not uniquely determined by these anchors",
        )?;
        Ok(w.map(|v| &v / &sum))
    }
}

#[derive(serde::Serialize)]
pub struct Scan {
    pub candidates: usize,
    pub unresolved_assignments: usize,
    pub unresolved: Vec<serde_json::Value>,
    pub next_offset: usize,
    pub total_assignments: usize,
}

pub fn scan(
    sets: &[Vec<Q>],
    image: Option<Q>,
    inputs: &[Q],
    targets: &[Q],
    opts: &Bounds,
    sink: &Shared,
) -> Result<Scan> {
    let start = std::time::Instant::now();
    let n = targets.len();
    require(n > 0 && !sets.is_empty(), "empty search domain")?;
    require(
        inputs.len() == if image.is_some() { 2 } else { 3 },
        "quadratic scan needs two inputs with --image or three without it",
    )?;
    let block = n
        .checked_pow(inputs.len() as u32)
        .ok_or("assignment count overflow")?;
    let total = block
        .checked_mul(sets.len())
        .ok_or("assignment count overflow")?;
    require(opts.offset <= total, "offset outside target domain")?;
    let mut report = Scan {
        candidates: 0,
        unresolved_assignments: 0,
        unresolved: vec![],
        next_offset: opts.offset,
        total_assignments: total,
    };
    // Validate all blocks even when resuming or stopping early.
    let families = sets
        .iter()
        .map(|roots| {
            require(
                roots.len() == sets[0].len(),
                "root sets must have equal size",
            )?;
            let family = Family::new(roots, image.clone().unwrap_or_else(|| 0.into()), inputs)?;
            let weights = if image.is_none() {
                Some(family.image_weights()?)
            } else {
                None
            };
            Ok((family, weights))
        })
        .collect::<Result<Vec<_>>>()?;
    'blocks: for (k, (mut family, weights)) in
        families.into_iter().enumerate().skip(opts.offset / block)
    {
        let a = &family.anchors;
        let delta = &a[0].0 - &a[1].0;
        let values: Vec<Vec<Q>> = if weights.is_none() {
            a.iter()
                .map(|(_, q)| targets.iter().map(|y| &(y - &family.image) / q).collect())
                .collect()
        } else {
            vec![]
        };
        for index in opts.offset.max(k * block)..(k + 1) * block {
            if report.candidates == opts.budget || start.elapsed().as_secs() >= opts.seconds {
                break 'blocks;
            }
            report.candidates += 1;
            report.next_offset = index + 1;
            let pair = if weights.is_some() { index / n } else { index };
            let (i, j) = (pair / n % n, pair % n);
            let quotients;
            let (first, second) = if let Some(w) = &weights {
                family.image = &(&(&w[0] * &targets[i]) + &(&w[1] * &targets[j]))
                    + &(&w[2] * &targets[index % n]);
                quotients = (
                    &(&targets[i] - &family.image) / &a[0].1,
                    &(&targets[j] - &family.image) / &a[1].1,
                );
                (&quotients.0, &quotients.1)
            } else {
                (&values[0][i], &values[1][j])
            };
            let u = &(first - second) / &delta;
            let v = first - &(&u * &a[0].0);
            let s = Polynomial::new(vec![v, u]);
            if s.degree() != 1 {
                continue;
            }
            if opts.irreducible
                && (-&(&s.coefficients()[0] / s.leading()))
                    .exact_nth_root(2)
                    .is_some()
            {
                continue;
            }
            let f = family.expand(&s);
            let g = match crate::graph::enumerate(&f, opts.limit) {
                Ok(g) => g,
                Err(e) => {
                    report.unresolved_assignments += 1;
                    if report.unresolved.len() < opts.detail_limit {
                        report.unresolved.push(serde_json::json!({"index":index,"root_set":k,"image":family.image,"error":e}));
                    }
                    eprintln!("assignment {index} unresolved: {e}");
                    continue;
                }
            };
            if g.points.len() + 1 >= opts.minimum
                && g.points.contains(&family.image)
                && family
                    .anchors
                    .iter()
                    .all(|(t, _)| g.points.iter().any(|x| x * x == *t))
                && sink.lock().unwrap().invariant(f, g.points)
            {
                break 'blocks;
            }
        }
    }
    Ok(report)
}
pub struct Bounds {
    pub detail_limit: usize,
    pub minimum: usize,
    pub limit: usize,
    pub budget: usize,
    pub seconds: u64,
    pub offset: usize,
    pub irreducible: bool,
}
