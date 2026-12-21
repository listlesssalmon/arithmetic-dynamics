use crate::{Result, arithmetic::Q, require};
use std::collections::BTreeSet;
pub fn grid(h: i64) -> Result<Vec<Q>> {
    require((1..=512).contains(&h), "height must be in 1..512")?;
    let mut values = BTreeSet::new();
    for q in 1..=h {
        for p in -h..=h {
            values.insert(Q::new(p.into(), q.into()));
        }
    }
    Ok(values.into_iter().collect())
}

use crate::{
    certificate::Certificate, fibre, graph, polynomial::Polynomial as Poly, pte_library::Pair,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Instant};

#[derive(Debug, PartialEq)]
pub enum Constraint {
    Always,
    Impossible,
    Parameter(Q),
}
pub struct Pencil {
    pub u: Poly,
    pub v: Poly,
}
impl Pencil {
    pub fn arrow(&self, w: &Q, y: &Q) -> Constraint {
        let v = self.v.eval(w);
        let diff = y - &self.u.eval(w);
        if !v.is_zero() {
            Constraint::Parameter(&diff / &v)
        } else if diff.is_zero() {
            Constraint::Always
        } else {
            Constraint::Impossible
        }
    }
    pub fn at(&self, t: &Q) -> Poly {
        self.u.add(&self.v.scale(t))
    }
    pub fn collisions(&self, inputs: &[Q], targets: &[Q]) -> BTreeMap<Q, BTreeSet<Q>> {
        let mut rows = BTreeMap::<Q, BTreeSet<Q>>::new();
        for w in inputs {
            for y in targets {
                if let Constraint::Parameter(t) = self.arrow(w, y) {
                    rows.entry(t).or_default().insert(w.clone());
                }
            }
        }
        rows
    }
}
pub struct Source {
    pub pencil: Pencil,
    pub marked: Vec<Q>,
    pub origin: Value,
}
pub fn raised(a: &[Q], b: &[Q], origin: Value) -> Result<Source> {
    let p = Poly::roots_poly(a);
    require(!b.is_empty(), "missing partner fibre")?;
    let k = p.eval(&b[0]);
    require(
        !k.is_zero() && b.iter().all(|x| p.eval(x) == k),
        "invalid partner fibre",
    )?;
    let v = p.scale(&(&Q::from(1) / &k));
    Ok(Source {
        pencil: Pencil {
            u: Poly::x().sub(&Poly::x().mul(&v)),
            v,
        },
        marked: [a, b].concat(),
        origin,
    })
}
pub fn orientations(pair: &Pair) -> Result<[Source; 2]> {
    pair.verified()?;
    Ok([
        raised(&pair.a, &pair.b, json!({"pair":pair,"roots":"a"}))?,
        raised(&pair.b, &pair.a, json!({"pair":pair,"roots":"b"}))?,
    ])
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Objective {
    pub minimum: usize,
    pub fixed: usize,
    pub periodic: usize,
    pub component: usize,
    pub preperiod: Option<usize>,
    pub period: Option<usize>,
    pub min_period: usize,
    pub min_preperiod: usize,
    pub portrait: Vec<usize>,
}
impl Objective {
    pub fn matches(&self, points: &[Q], next: &[Q]) -> bool {
        if points.len() + 1 < self.minimum {
            return false;
        }
        let components = graph::components(points, next);
        let mut fixed = 0;
        let mut periodic = 0;
        let mut largest = 0;
        let mut orbit = false;
        for c in components {
            let n = c.cycle.len();
            fixed += usize::from(n == 1);
            periodic += n;
            largest = largest.max(n + c.tails.len());
            if n >= self.min_period
                && c.tails.iter().map(Vec::len).max().unwrap_or(0) >= self.min_preperiod
                && self.period.is_none_or(|k| k == n)
                && self
                    .preperiod
                    .is_none_or(|m| m == 0 || c.tails.iter().any(|t| t.len() == m))
            {
                orbit = true;
            }
        }
        embedded(&self.portrait, points, next)
            && fixed >= self.fixed
            && periodic >= self.periodic
            && largest >= self.component
            && (orbit
                || (self.preperiod.is_none()
                    && self.period.is_none()
                    && self.min_period == 0
                    && self.min_preperiod == 0))
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Finding {
    pub origin: Value,
    pub seed_projective: usize,
    pub certificate: Certificate,
    pub unresolved: Option<String>,
    pub meets_objective: bool,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Run {
    pub settings: Value,
    pub next_offset: usize,
    pub matched: usize,
    pub examined: usize,
    pub rejected: usize,
    pub unresolved: usize,
    pub duplicates: usize,
    pub degree_drops: usize,
    pub best_complete: Option<usize>,
    pub best_lower_bound: Option<usize>,
    pub stopped: String,
    pub elapsed_ms: u128,
    pub findings: Vec<Finding>,
}
pub struct Controls {
    pub degree: usize,
    pub seconds: u64,
    pub budget: usize,
    pub count: usize,
    pub limit: usize,
    pub offset: usize,
    pub objective: Objective,
}
pub fn complete(f: &Poly, limit: usize) -> Result<Certificate> {
    let g = graph::enumerate(f, limit)?;
    Ok(Certificate::CompleteGraph {
        polynomial: f.coefficients().to_vec(),
        points: g.points,
        successors: g.successors,
        grid_limit: limit,
        radius: None,
        growth: None,
    })
}
pub fn invariant(f: &Poly, points: Vec<Q>) -> Certificate {
    Certificate::InvariantSet {
        polynomial: f.coefficients().to_vec(),
        successors: points.iter().map(|x| f.eval(x)).collect(),
        points,
    }
}
pub fn search(sources: &[Source], grid: &[Q], c: &Controls, settings: Value) -> Result<Run> {
    search_with_progress(sources, grid, c, settings, |_| {})
}
pub fn search_with_progress(
    sources: &[Source],
    grid: &[Q],
    c: &Controls,
    settings: Value,
    mut progress: impl FnMut(&Run),
) -> Result<Run> {
    require(!sources.is_empty(), "no applicable source")?;
    let mut run = Run {
        settings,
        stopped: "bounded schedule exhausted".into(),
        ..Default::default()
    };
    let start = Instant::now();
    let mut seen = BTreeSet::new();
    let mut index = 0;
    'outer: for batch in sources.chunks(16) {
        let mut schedule = vec![];
        for src in batch {
            if start.elapsed().as_secs() >= c.seconds {
                run.stopped = "time".into();
                break 'outer;
            }
            if run.examined >= c.budget {
                run.stopped = "budget".into();
                break 'outer;
            }
            if run.matched >= c.count {
                run.stopped = "count".into();
                break 'outer;
            }
            if src.pencil.v == Poly::zero() {
                schedule.push((src, vec![(Q::from(0), BTreeSet::new())].into_iter()));
                continue;
            }
            let targets = if src.marked.is_empty() {
                grid
            } else {
                &src.marked
            };
            require(
                grid.len().saturating_mul(targets.len()) <= 250000,
                "collision domain too large, reduce height",
            )?;
            let mut values = src.pencil.collisions(grid, targets);
            for t in grid {
                values.entry(t.clone()).or_default();
            }
            let mut rows = values.into_iter().collect::<Vec<_>>();
            rows.sort_by_key(|(_, ws)| std::cmp::Reverse(ws.len()));
            schedule.push((src, rows.into_iter()));
        }
        loop {
            let mut advanced = false;
            for (src, rows) in &mut schedule {
                let Some((t, ws)) = rows.next() else { continue };
                advanced = true;
                index += 1;
                if index <= c.offset {
                    continue;
                }
                if start.elapsed().as_secs() >= c.seconds {
                    run.stopped = "time".into();
                    break 'outer;
                }
                if run.examined >= c.budget {
                    run.stopped = "budget".into();
                    break 'outer;
                }
                if run.matched >= c.count {
                    run.stopped = "count".into();
                    break 'outer;
                }
                run.examined += 1;
                run.next_offset = index;
                if run.examined % 100 == 0 {
                    progress(&run);
                }
                let f = src.pencil.at(&t);
                if f.degree() != c.degree {
                    run.degree_drops += 1;
                    continue;
                }

                let mut support = src.marked.clone();
                support.extend_from_slice(grid);
                support.push(t.clone());
                support.sort();
                support.dedup();
                if !seen.insert((f.coefficients().to_vec(), support.clone())) {
                    run.duplicates += 1;
                    continue;
                }
                let points = fibre::core(&support, support.iter().map(|x| f.eval(x)));
                let seed = points.len() + 1;
                let lower = invariant(&f, points);
                lower.verify()?;
                let best = run.best_lower_bound.is_none_or(|v| seed > v);
                if best {
                    run.best_lower_bound = Some(seed);
                }
                let (certificate, unresolved, keep) = match complete(&f, c.limit) {
                    Ok(full @ Certificate::CompleteGraph { .. }) => {
                        let Certificate::CompleteGraph { ref points, .. } = full else {
                            unreachable!()
                        };
                        let record = run.best_complete.is_none_or(|v| points.len() + 1 > v);
                        if record {
                            run.best_complete = Some(points.len() + 1);
                        }
                        (full, None, record)
                    }
                    Ok(_) => unreachable!(),
                    Err(e) => {
                        run.unresolved += 1;
                        (lower, Some(e), true)
                    }
                };
                let meets_objective = match &certificate {
                    Certificate::CompleteGraph {
                        points, successors, ..
                    }
                    | Certificate::InvariantSet {
                        points, successors, ..
                    } => c.objective.matches(points, successors),
                    _ => unreachable!(),
                };
                if meets_objective {
                    run.matched += 1;
                } else if unresolved.is_none() {
                    run.rejected += 1;
                }
                if meets_objective || keep {
                    run.findings.push(Finding{origin:json!({"source":src.origin,"parameter":t,"inputs":ws,"index":index-1}),seed_projective:seed,certificate,unresolved,meets_objective});
                }
            }
            if !advanced {
                break;
            }
        }
    }
    if run.examined == 0 {
        run.next_offset = c.offset;
    }
    run.elapsed_ms = start.elapsed().as_millis();
    Ok(run)
}

/// Injective finite functional graph embedding. Propagate each assigned
/// vertex around its entire forward orbit before branching again.
fn embedded(pattern: &[usize], points: &[Q], next: &[Q]) -> bool {
    if pattern.is_empty() {
        return true;
    }
    if pattern.len() > points.len() || pattern.iter().any(|&i| i >= pattern.len()) {
        return false;
    }
    let indices: BTreeMap<_, _> = points.iter().enumerate().map(|(i, x)| (x, i)).collect();
    let arrows: Vec<_> = next.iter().map(|x| indices[x]).collect();
    fn extend(pattern: &[usize], arrows: &[usize], assigned: &[Option<usize>]) -> bool {
        let Some(first) = assigned.iter().position(Option::is_none) else {
            return true;
        };
        'candidate: for candidate in 0..arrows.len() {
            let mut map = assigned.to_vec();
            let (mut i, mut j) = (first, candidate);
            while map[i].is_none() {
                if map.contains(&Some(j)) {
                    continue 'candidate;
                }
                map[i] = Some(j);
                i = pattern[i];
                j = arrows[j];
            }
            if map[i] == Some(j) && extend(pattern, arrows, &map) {
                return true;
            }
        }
        false
    }
    extend(pattern, &arrows, &vec![None; pattern.len()])
}

impl Source {
    /// Intersect the pencil with the requested parity subspace. A unique
    /// parameter gives a constant pencil, evaluated just once by the scheduler.
    pub fn symmetric(mut self, parity: usize) -> Option<Self> {
        let mut forced = None;
        for i in (1 - parity..=self.pencil.u.degree().max(self.pencil.v.degree())).step_by(2) {
            let coefficient = |p: &Poly| p.coefficients().get(i).cloned().unwrap_or(0.into());
            let (u, v) = (coefficient(&self.pencil.u), coefficient(&self.pencil.v));
            if v.is_zero() {
                if !u.is_zero() {
                    return None;
                }
            } else {
                let t = &(-&u) / &v;
                if forced.as_ref().is_some_and(|x| *x != t) {
                    return None;
                }
                forced = Some(t);
            }
        }
        if let Some(t) = forced {
            self.pencil.u = self.pencil.at(&t);
            self.pencil.v = Poly::zero();
            self.origin = json!({"construction":self.origin,"forced_parameter":t});
            self.marked.push(t);
        }
        Some(self)
    }
}

/// Reuse fibres, cycles and whole components as arrow constraints.
/// The extra monomial lifts the direction to the requested degree.
pub fn perturbations(cert: &Certificate, degree: usize) -> Result<Vec<Source>> {
    let Certificate::CompleteGraph {
        polynomial,
        points,
        successors,
        ..
    } = cert
    else {
        return Err("perturbations require a complete graph".into());
    };
    cert.verify()?;
    let f = Poly::new(polynomial.clone());
    require(degree >= f.degree(), "target degree below base degree")?;
    let mut groups = BTreeSet::new();
    let mut fibres = BTreeMap::<&Q, Vec<Q>>::new();
    for (x, y) in points.iter().zip(successors) {
        fibres.entry(y).or_default().push(x.clone());
    }
    groups.extend(fibres.into_values());
    let mut periodic = vec![];
    for component in graph::components(points, successors) {
        let mut all = component.cycle;
        periodic.extend_from_slice(&all);
        all.sort();
        groups.insert(all.clone());
        all.extend(component.tails.into_iter().map(|t| t[0].clone()));
        all.sort();
        groups.insert(all);
    }
    periodic.sort();
    groups.insert(periodic);
    groups.insert(points.clone());
    let mut out = vec![];
    for keep in groups {
        if keep.is_empty() || keep.len() > degree {
            continue;
        }
        let v = Poly::roots_poly(&keep).mul(&Poly::x().pow(degree - keep.len()));
        out.push(Source {
            pencil: Pencil { u: f.clone(), v },
            marked: points.clone(),
            origin: json!({"base":polynomial,"preserve":keep}),
        });
    }
    Ok(out)
}

pub fn partial_sources(roots: &[Q], grid: &[Q]) -> Result<Vec<Source>> {
    let fam = fibre::Fibres::new(roots, grid)?;
    fam.partners()
        .map(|(_, b)| raised(roots, b, json!({"roots":roots,"partner":b})))
        .collect()
}
