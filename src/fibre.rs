//! Level sets of one monic polynomial on a supplied rational support.
use crate::{Result, arithmetic::Q, polynomial::Polynomial, require};
use std::collections::{BTreeMap, BTreeSet};

pub struct Fibres {
    p: Polynomial,
    levels: BTreeMap<Q, Vec<Q>>,
    support: Vec<Q>,
    preimages: Vec<Q>,
}
/// Determine the largest forward-invariant subset of the sampled support.
/// Reverse deletion keeps all sampled iterated preimages of surviving cycles.
pub fn core(support: &[Q], images: impl Iterator<Item = Q>) -> Vec<Q> {
    let mut reverse = vec![Vec::new(); support.len()];
    let mut removed = vec![false; support.len()];
    let mut pending = Vec::new();
    for (i, y) in images.enumerate() {
        match support.binary_search(&y) {
            Ok(j) => reverse[j].push(i),
            Err(_) => pending.push(i),
        }
    }
    while let Some(i) = pending.pop() {
        removed[i] = true;
        pending.extend(&reverse[i]);
    }
    support
        .iter()
        .zip(removed)
        .filter(|(_, r)| !r)
        .map(|(x, _)| x.clone())
        .collect()
}

impl Fibres {
    pub fn new(roots: &[Q], support: &[Q]) -> Result<Self> {
        let distinct: BTreeSet<_> = roots.iter().collect();
        require(
            roots.len() >= 2 && distinct.len() == roots.len(),
            "need at least two distinct roots and no repetitions",
        )?;
        let support: Vec<_> = roots
            .iter()
            .chain(support)
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let p = Polynomial::roots_poly(roots);
        let mut levels = BTreeMap::<Q, Vec<Q>>::new();
        for x in &support {
            levels.entry(p.eval(x)).or_default().push(x.clone());
        }
        Ok(Self {
            p,
            levels,
            support,
            preimages: Vec::new(),
        })
    }
    /// Extra coordinates are only pulled in along paths ending in a seed orbit.
    pub fn probe_preimages(&mut self, extra: &[Q]) {
        self.preimages = extra
            .iter()
            .filter(|x| self.support.binary_search(x).is_err())
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
    }
    fn submit(
        &self,
        mut points: Vec<Q>,
        min: usize,
        make: impl FnOnce() -> Polynomial,
        visit: &mut impl FnMut(Polynomial, Vec<Q>) -> bool,
    ) -> bool {
        if self.preimages.is_empty() && points.len() < min {
            return false;
        }
        let f = make();
        if !self.preimages.is_empty() {
            let mut known: BTreeSet<_> = points.iter().cloned().collect();
            let mut reverse = BTreeMap::<Q, Vec<Q>>::new();
            for x in self
                .support
                .iter()
                .chain(&self.preimages)
                .filter(|x| !known.contains(*x))
            {
                reverse.entry(f.eval(x)).or_default().push(x.clone());
            }
            while let Some(y) = points.pop() {
                for x in reverse.remove(&y).unwrap_or_default() {
                    known.insert(x.clone());
                    points.push(x);
                }
            }
            points = known.into_iter().collect();
        }
        points.len() >= min && visit(f, points)
    }
    pub fn partners(&self) -> impl Iterator<Item = (&Q, &Vec<Q>)> {
        self.levels.iter().filter(|(k, _)| !k.is_zero())
    }
    /// Equal-sized full levels are ideal PTE partners by Newton's identities.
    pub fn pte(&self) -> impl Iterator<Item = (&Q, &Vec<Q>)> {
        self.levels
            .iter()
            .filter(|(k, v)| !k.is_zero() && v.len() == self.p.degree())
    }
    /// The minimum counts finite points in the returned invariant subset.
    pub fn search(
        &self,
        raise: bool,
        min: usize,
        worker: usize,
        stride: usize,
        mut expired: impl FnMut() -> bool,
        mut visit: impl FnMut(Polynomial, Vec<Q>) -> bool,
    ) -> usize {
        let mut tried = 0;
        let values: Vec<_> = self.support.iter().map(|x| self.p.eval(x)).collect();

        for k in self.levels.keys().filter(|k| !k.is_zero()) {
            for u in self.support.iter().skip(worker).step_by(stride) {
                if raise {
                    if expired() {
                        return tried;
                    }
                    tried += 1;
                    let points = core(
                        &self.support,
                        self.support
                            .iter()
                            .zip(&values)
                            .map(|(x, p)| x + &(&(&(u - x) * p) / k)),
                    );
                    if self.submit(
                        points,
                        min,
                        || {
                            Polynomial::x().add(
                                &Polynomial::new(vec![u.clone(), (-1).into()])
                                    .mul(&self.p)
                                    .scale(&(&Q::from(1) / k)),
                            )
                        },
                        &mut visit,
                    ) {
                        return tried;
                    }
                } else {
                    for v in &self.support {
                        if v == u {
                            continue;
                        }
                        if expired() {
                            return tried;
                        }
                        tried += 1;
                        let scale = &(v - u) / k;

                        let points = core(&self.support, values.iter().map(|p| &(p * &scale) + u));
                        if self.submit(
                            points,
                            min,
                            || self.p.scale(&scale).add(&Polynomial::new(vec![u.clone()])),
                            &mut visit,
                        ) {
                            return tried;
                        }
                    }
                }
            }
        }
        tried
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pte_and_bounded_oracle() {
        let support: Vec<Q> = (-3..=3).map(Q::from).collect();
        let roots = [Q::from(-1), Q::from(1)];
        let family = Fibres::new(&roots, &support).unwrap();
        assert_eq!(family.pte().count(), 2);
        for raise in [false, true] {
            let mut observed = BTreeSet::new();
            family.search(
                raise,
                1,
                0,
                1,
                || false,
                |f, points| {
                    let expected: Vec<_> = support
                        .iter()
                        .filter(|x| {
                            let mut y = (*x).clone();
                            for _ in 0..support.len() {
                                y = f.eval(&y);
                                if !support.contains(&y) {
                                    return false;
                                }
                            }
                            true
                        })
                        .cloned()
                        .collect();
                    assert_eq!(points, expected);
                    observed.insert(f.coefficients().to_vec());
                    false
                },
            );
            let mut expected = BTreeSet::new();
            for x in &support {
                let k = family.p.eval(x);
                if k.is_zero() {
                    continue;
                }
                for u in &support {
                    for v in &support {
                        if v == u {
                            continue;
                        }
                        let f = if raise {
                            Polynomial::x().add(
                                &Polynomial::new(vec![u.clone(), (-1).into()])
                                    .mul(&family.p)
                                    .scale(&(&Q::from(1) / &k)),
                            )
                        } else {
                            family
                                .p
                                .scale(&(&(v - u) / &k))
                                .add(&Polynomial::new(vec![u.clone()]))
                        };
                        if support.iter().any(|x| {
                            let mut y = x.clone();
                            (0..support.len()).all(|_| {
                                y = f.eval(&y);
                                support.contains(&y)
                            })
                        }) {
                            expected.insert(f.coefficients().to_vec());
                        }
                    }
                }
            }
            assert_eq!(observed, expected);
        }
    }
}
