use crate::{
    data,
    exact::{Q, Z},
    math::{self, Result, require},
    search::combinations,
    verify,
};
use std::{
    collections::{BTreeMap, HashMap},
    time::Instant,
};

const PRIME: i64 = 4_294_967_291;
const MAX: usize = 24;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cycle,
    Odd,
    Tail,
}
pub struct Options {
    pub degree: usize,
    pub budget: u64,
    pub width: usize,
    pub trials: usize,
    pub seed: u64,
    pub skip_trials: usize,
}
pub struct Outcome {
    pub leaves: u64,
    pub trials: usize,
    pub certificate: Option<Vec<Q>>,
    pub exhausted: bool,
}
type Matrix = Vec<Vec<Vec<i64>>>;

fn range(n: usize) -> Vec<usize> {
    (0..n).collect()
}
fn bits(mask: u32) -> impl Iterator<Item = usize> {
    let mut m = mask;
    std::iter::from_fn(move || {
        if m == 0 {
            return None;
        }
        let j = m.trailing_zeros() as usize;
        m &= m - 1;
        Some(j)
    })
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for j in (1..xs.len()).rev() {
            xs.swap(j, (self.next() % (j as u64 + 1)) as usize);
        }
    }
}

struct Engine {
    x: Vec<Q>,
    degree: usize,
    kind: Kind,
    matrix: Matrix, // [source][target][vanishing moment]
    signed: bool,
    dimension: usize,
    budget: u64,
    leaves: u64,
}
impl Engine {
    fn new(x: Vec<Q>, kind: Kind, opts: &Options) -> Result<Self> {
        require(
            x.len() <= MAX && math::distinct(&x),
            "need distinct nodes, maximum 24",
        )?;
        let signed = kind == Kind::Odd;
        if signed {
            require(
                opts.degree % 2 == 1 && x.iter().all(|q| q.n.sign() > 0),
                "odd search needs odd degree and positive representatives",
            )?;
        }
        let d = if signed { opts.degree / 2 } else { opts.degree };
        require(x.len() > d && d >= 1, "too few interpolation nodes")?;
        let points = if signed {
            x.iter().map(|q| q.pow(2)).collect()
        } else {
            x.clone()
        };
        let dimension = x.len() - d - 1;
        let mut matrix = vec![vec![vec![0; dimension]; x.len()]; x.len()];
        for (m, row) in math::moment_rows(&points, dimension).iter().enumerate() {
            let products: Vec<_> = row
                .iter()
                .enumerate()
                .flat_map(|(i, c)| {
                    let c = if signed { c / &x[i] } else { c.clone() };
                    x.iter().map(move |y| &c * y)
                })
                .collect();
            let ints = math::reduced_integer_row(&products);
            for (k, z) in ints.iter().enumerate() {
                matrix[k / x.len()][k % x.len()][m] = z.modulo(PRIME as u64) as i64;
            }
        }
        Ok(Self {
            x,
            degree: opts.degree,
            kind,
            matrix,
            signed,
            dimension,
            budget: opts.budget,
            leaves: 0,
        })
    }

    fn accept(&self, arrows: &[usize], start: usize) -> Option<Vec<Q>> {
        let n = self.x.len();
        let mut path = Vec::new();
        let (mut vertex, mut negative) = (start, false);
        let mut seen = 0u64;
        let length = if self.signed { 2 * n } else { n };
        for _ in 0..length {
            let index = vertex + if negative { n } else { 0 };
            if seen & (1u64 << index) != 0 {
                return None;
            }
            seen |= 1u64 << index;
            path.push(if negative {
                -&self.x[vertex]
            } else {
                self.x[vertex].clone()
            });
            let next = arrows[vertex];
            vertex = next & 31;
            negative ^= next & 32 != 0;
        }
        if self.kind == Kind::Tail {
            if arrows[vertex] != vertex || path.last() != Some(&self.x[vertex]) {
                return None;
            }
        } else if vertex != start || negative {
            return None;
        }
        verify::ordered(self.degree, &path, self.kind == Kind::Tail).ok()?;
        Some(path)
    }

    /// Join the free assignments after subtracting the contribution of fixed arrows.
    fn join(
        &mut self,
        fixed: &[usize],
        active: &[usize],
        available: u32,
        start: usize,
    ) -> Option<Vec<Q>> {
        match self.dimension {
            0 => self.join_rows::<0>(fixed, active, available, start),
            1 => self.join_rows::<1>(fixed, active, available, start),
            2 => self.join_rows::<2>(fixed, active, available, start),
            3 => self.join_rows::<3>(fixed, active, available, start),
            4 => self.join_rows::<4>(fixed, active, available, start),
            _ => self.join_rows::<MAX>(fixed, active, available, start),
        }
    }

    fn join_rows<const K: usize>(
        &mut self,
        fixed: &[usize],
        active: &[usize],
        available: u32,
        start: usize,
    ) -> Option<Vec<Q>> {
        let midpoint = active.len() / 2;
        let (lhs, rhs) = active.split_at(midpoint);
        let mut need = [0; MAX];
        for i in 0..self.x.len() {
            if active.contains(&i) {
                continue;
            }
            let v = fixed[i];
            for (j, n) in need.iter_mut().enumerate().take(self.dimension) {
                *n -= self.matrix[i][v & 31][j] * if v & 32 != 0 { -1 } else { 1 };
            }
        }
        // Submask order is fixed. Each table stores all colliding left assignments.
        let mut sub = available;
        loop {
            if sub.count_ones() as usize == midpoint {
                let mut table = HashMap::<[u32; K], usize>::new();
                let mut codes = Vec::<(u128, Option<usize>)>::new();
                let mut sums = [0; MAX];
                let mut leaves = 0;
                walk(
                    &self.matrix,
                    lhs,
                    sub,
                    self.signed,
                    &mut sums,
                    0,
                    &mut leaves,
                    self.budget - self.leaves,
                    &mut |s, packed| {
                        let previous = table.insert(key(s, &[0; MAX], false), codes.len());
                        codes.push((packed, previous));
                        false
                    },
                );
                self.leaves += leaves;
                if self.leaves >= self.budget {
                    return None;
                }
                let mut found = None;
                let mut leaves = 0;
                walk(
                    &self.matrix,
                    rhs,
                    available ^ sub,
                    self.signed,
                    &mut sums,
                    0,
                    &mut leaves,
                    self.budget - self.leaves,
                    &mut |s, packed| {
                        let mut next = table.get(&key(s, &need, true)).copied();
                        if next.is_none() {
                            return false;
                        }
                        let mut arrows = fixed.to_vec();
                        decode(&mut arrows, rhs, packed);
                        while let Some(i) = next {
                            let (left, previous) = codes[i];
                            next = previous;
                            decode(&mut arrows, lhs, left);
                            if let Some(path) = self.accept(&arrows, start) {
                                found = Some(path);
                                return true;
                            }
                        }
                        false
                    },
                );
                self.leaves += leaves;
                if found.is_some() || self.leaves >= self.budget {
                    return found;
                }
            }
            if sub == 0 {
                break;
            }
            sub = (sub - 1) & available;
        }
        None
    }
}

fn key<const K: usize>(s: &[i64; MAX], need: &[i64; MAX], opposite: bool) -> [u32; K] {
    std::array::from_fn(|i| {
        let x = if opposite { need[i] - s[i] } else { s[i] };
        x.rem_euclid(PRIME) as u32
    })
}
fn decode(arrows: &mut [usize], nodes: &[usize], mut code: u128) {
    for &i in nodes.iter().rev() {
        arrows[i] = (code & 63) as usize;
        code >>= 6;
    }
}
fn walk(
    m: &Matrix,
    nodes: &[usize],
    mask: u32,
    signed: bool,
    sums: &mut [i64; MAX],
    packed: u128,
    leaves: &mut u64,
    budget: u64,
    visit: &mut impl FnMut(&[i64; MAX], u128) -> bool,
) -> bool {
    if *leaves >= budget {
        return true;
    }
    let Some((&i, rest)) = nodes.split_first() else {
        *leaves += 1;
        return visit(sums, packed);
    };
    for j in bits(mask) {
        if i == j {
            continue;
        } // full cycle / nonterminal tail / single cycle on magnitudes
        let values = &m[i][j];
        for neg in 0..=usize::from(signed) {
            let sign = if neg == 0 { 1 } else { -1 };
            for (s, v) in sums.iter_mut().zip(values) {
                *s += sign * v;
            }
            let stop = walk(
                m,
                rest,
                mask ^ (1 << j),
                signed,
                sums,
                (packed << 6) | ((j | neg * 32) as u128),
                leaves,
                budget,
                visit,
            );
            for (s, v) in sums.iter_mut().zip(values) {
                *s -= sign * v;
            }
            if stop {
                return true;
            }
        }
    }
    false
}

const RESIDUE_PRIMES: [u64; 19] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67,
];

/// The d+1 distinct residue case certifies that the interpolant is p-integral.
fn residue_classes(x: &[Q], p: u64, d: usize) -> Option<BTreeMap<u64, Vec<usize>>> {
    if p <= d as u64 || x.iter().any(|a| a.d.modulo(p) == 0) {
        return None;
    }
    let mut classes = BTreeMap::<u64, Vec<usize>>::new();
    for (i, a) in x.iter().enumerate() {
        let (n, d) = (a.n.modulo(p), a.d.modulo(p));
        let y = (0..p).find(|y| y * d % p == n).unwrap();
        classes.entry(y).or_default().push(i);
    }
    (classes.len() > d).then_some(classes)
}

/// Equal residues have equal successor residues. On a single cycle the
/// induced orbit visits each occupied residue class equally often.
fn admissible_cycle_residues(x: &[Q], kind: Kind, d: usize) -> bool {
    let lifted: Vec<_>;
    let nodes = if kind == Kind::Odd {
        lifted = x.iter().cloned().chain(x.iter().map(|q| -q)).collect();
        &lifted[..]
    } else {
        x
    };
    RESIDUE_PRIMES
        .into_iter()
        .filter_map(|p| residue_classes(nodes, p, d))
        .all(|classes| {
            nodes.len() % classes.len() == 0
                && classes
                    .values()
                    .all(|group| group.len() == nodes.len() / classes.len())
        })
}

/// Every repeated residue class on a single fixed-point tail must be its terminal suffix.
fn tail_suffix(x: &[Q], d: usize) -> Option<Vec<usize>> {
    let mut suffix = Vec::new();
    for classes in RESIDUE_PRIMES
        .into_iter()
        .filter_map(|p| residue_classes(x, p, d))
    {
        let mut repeat = classes.into_values().filter(|s| s.len() > 1);
        if let Some(mut group) = repeat.next() {
            if repeat.next().is_some() {
                return None;
            }
            if group.len() < suffix.len() {
                std::mem::swap(&mut group, &mut suffix);
            }
            if !suffix.iter().all(|i| group.contains(i)) {
                return None;
            }
            suffix = group;
        }
    }
    Some(suffix)
}

pub fn search(mut x: Vec<Q>, kind: Kind, opts: &Options) -> Result<Outcome> {
    x.sort();
    let mut engine = Engine::new(x, kind, opts)?;
    let n = engine.x.len();
    let full = (1u32 << n) - 1;
    if kind != Kind::Tail && !admissible_cycle_residues(&engine.x, kind, opts.degree) {
        return Ok(Outcome {
            leaves: 0,
            trials: 0,
            certificate: None,
            exhausted: true,
        });
    }
    let suffix = if kind == Kind::Tail {
        let Some(s) = tail_suffix(&engine.x, opts.degree) else {
            return Ok(Outcome {
                leaves: 0,
                trials: 0,
                certificate: None,
                exhausted: true,
            });
        };
        s
    } else {
        vec![]
    };
    let mut trials = 0;
    let mut hit = None;
    let exhaustive = opts.width >= n - usize::from(kind == Kind::Tail);
    if exhaustive {
        let mut fixed = vec![0; n];
        if kind != Kind::Tail {
            hit = engine.join(&fixed, &range(n), full, 0);
        } else {
            'starts: for end in 0..n {
                if !suffix.is_empty() && !suffix.contains(&end) {
                    continue;
                }
                for start in 0..n {
                    if start == end || suffix.contains(&start) {
                        continue;
                    }
                    let active: Vec<_> = range(n).into_iter().filter(|&i| i != end).collect();
                    fixed[end] = end;
                    hit = engine.join(&fixed, &active, full ^ (1 << start), start);
                    if hit.is_some() || engine.leaves >= opts.budget {
                        break 'starts;
                    }
                }
            }
        }
    } else {
        require(!engine.signed, "odd-cycle uses full signed assignments")?;
        let mut rng = Rng(opts.seed);
        for trial in 0..opts.trials.saturating_add(opts.skip_trials) {
            let mut path: Vec<_> = range(n)
                .into_iter()
                .filter(|i| !suffix.contains(i))
                .collect();
            let mut end = suffix.clone();
            if trial % 3 == 0 {
                let rotation = (rng.next() % (path.len() as u64)) as usize;
                path.rotate_left(rotation);
            } else if trial % 3 == 1 {
                for _ in 0..3 {
                    let i = (rng.next() % (path.len() as u64)) as usize;
                    let j = (rng.next() % (path.len() as u64)) as usize;
                    path.swap(i, j);
                }
            } else {
                rng.shuffle(&mut path);
            }
            rng.shuffle(&mut end);
            path.extend(end);
            let mut fixed = vec![0; n];
            for w in path.windows(2) {
                fixed[w[0]] = w[1];
            }
            fixed[path[n - 1]] = if kind == Kind::Tail {
                path[n - 1]
            } else {
                path[0]
            };
            let mut active = path[..n - usize::from(kind == Kind::Tail)].to_vec();
            rng.shuffle(&mut active);
            active.truncate(opts.width);
            if trial < opts.skip_trials {
                continue;
            }
            trials += 1;
            let available = active.iter().fold(0, |m, &i| m | (1 << fixed[i]));
            hit = engine.join(&fixed, &active, available, path[0]);
            if hit.is_some() || engine.leaves >= opts.budget {
                break;
            }
        }
    }
    Ok(Outcome {
        leaves: engine.leaves,
        trials,
        exhausted: exhaustive && hit.is_none() && engine.leaves < opts.budget,
        certificate: hit,
    })
}

/// The manuscript's binomial polynomial modifies only the last arrow.
pub fn elementary(degree: usize, tail: bool) -> Result<()> {
    require(
        (2..=128).contains(&degree),
        "elementary orbit degree must be 2–128",
    )?;
    let nodes: Vec<_> = (0..=degree as i64).map(Q::from).collect();
    let factorial = (2..=degree as i64).fold(Z::from(1), |value, k| value.mul_i(k));
    let numerator = if tail { -1 } else { -(degree as i64 + 1) };
    let scale = Q::new(Z::from(numerator), factorial);
    let mut polynomial: Vec<_> = math::roots(&nodes[..degree])
        .iter()
        .map(|c| c * &scale)
        .collect();
    polynomial[0] = &polynomial[0] + &Q::from(1);
    polynomial[1] = &polynomial[1] + &Q::from(1);
    let mode = if tail {
        "elementary-tail"
    } else {
        "elementary-cycle"
    };
    println!(
        "{}",
        serde_json::json!({
            "mode": mode, "level": 4, "degree": degree, "length": nodes.len() - usize::from(tail),
            "orbit": nodes.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "coefficients": polynomial.iter().map(ToString::to_string).collect::<Vec<_>>()
        })
    );
    println!("done mode={mode} visited=1");
    Ok(())
}

pub fn run(
    kind: Kind,
    x: Option<Vec<Q>>,
    span: i64,
    min_span: i64,
    denominator: i64,
    length: usize,
    grid_limit: usize,
    opts: &Options,
) -> Result<()> {
    let time = Instant::now();
    let (name, tail) = match kind {
        Kind::Cycle => ("cycle", false),
        Kind::Odd => ("odd-cycle", false),
        Kind::Tail => ("tail", true),
    };
    let level = if x.is_some() { 3 } else { 4 };
    let mut grids = 0;
    let mut leaves = 0u64;
    let mut found = false;
    let mut error = None;
    let mut visit = |set: &[Q]| {
        grids += 1;
        let options = Options {
            budget: opts.budget.saturating_sub(leaves),
            ..*opts
        };
        match search(set.to_vec(), kind, &options) {
            Ok(hit) => {
                leaves += hit.leaves;
                println!(
                    "orbit mode={name} level={level} degree={} points={} leaves={} total_leaves={} trials={} exhausted={} seed={} skip_trials={} width={} elapsed_ms={}",
                    opts.degree,
                    data::seq(set),
                    hit.leaves,
                    leaves,
                    hit.trials,
                    hit.exhausted,
                    opts.seed,
                    opts.skip_trials,
                    opts.width,
                    time.elapsed().as_millis()
                );
                if let Some(path) = hit.certificate {
                    let polynomial = verify::ordered(opts.degree, &path, tail).unwrap();
                    let length = path.len() - usize::from(tail);
                    println!(
                        "{{\"mode\":\"{name}\",\"level\":{level},\"degree\":{},\"length\":{length},\"orbit\":{},\"coefficients\":{},\"verified\":true}}",
                        opts.degree,
                        data::json_list(&path),
                        data::json_list(&polynomial)
                    );
                    found = true;
                }
            }
            Err(e) => error = Some(e),
        }
        !found && error.is_none() && leaves < opts.budget && grids < grid_limit
    };
    if let Some(x) = x {
        require(
            min_span == 0,
            "min-span applies only to generated integer grids",
        )?;
        visit(&x);
    } else {
        require(
            (1..=10_000).contains(&span)
                && (0..=span).contains(&min_span)
                && (denominator == 1 || min_span == 0)
                && (1..=100).contains(&denominator)
                && length >= 2
                && length <= 2 * MAX
                && grid_limit > 0,
            "invalid grid bounds",
        )?;
        require(
            kind != Kind::Odd || length % 2 == 0,
            "odd signed length must be even",
        )?;
        let n = if kind == Kind::Odd {
            length / 2
        } else {
            length + usize::from(tail)
        };
        require(
            n <= MAX
                && n > if kind == Kind::Odd {
                    opts.degree / 2
                } else {
                    opts.degree
                },
            "too few or too many grid nodes",
        )?;
        if denominator > 1 {
            let pool: Vec<_> = crate::search::bounded_points(span, denominator)
                .into_iter()
                .filter(|q| q.n.sign() > 0)
                .collect();
            combinations(&pool, n - usize::from(kind != Kind::Odd), |set| {
                if kind == Kind::Odd {
                    return visit(set);
                }
                let mut nodes = vec![0.into()];
                nodes.extend_from_slice(set);
                visit(&nodes)
            });
        } else if kind == Kind::Odd {
            if min_span == 0 {
                let pool: Vec<_> = (1..=span).map(Q::from).collect();
                combinations(&pool, n, visit);
            } else {
                for max in min_span.max(n as i64)..=span {
                    let pool: Vec<_> = (1..max).map(Q::from).collect();
                    let mut stop = false;
                    combinations(&pool, n - 1, |prefix| {
                        let mut nodes = prefix.to_vec();
                        nodes.push(max.into());
                        stop = !visit(&nodes);
                        !stop
                    });
                    if stop {
                        break;
                    }
                }
            }
        } else {
            'diameters: for diameter in (n as i64 - 1).max(min_span)..=span {
                let pool: Vec<_> = (1..diameter).map(Q::from).collect();
                let mut stop = false;
                combinations(&pool, n - 2, |middle| {
                    let mut nodes = vec![0.into()];
                    nodes.extend_from_slice(middle);
                    nodes.push(diameter.into());
                    let reflected: Vec<_> =
                        nodes.iter().rev().map(|x| &Q::from(diameter) - x).collect();
                    let gcd = nodes.iter().fold(Z::zero(), |g, x| g.gcd(&x.n));
                    if nodes > reflected || gcd.to_i64() != Some(1) {
                        return true;
                    }
                    stop = !visit(&nodes);
                    !stop
                });
                if stop {
                    break 'diameters;
                }
            }
        }
    }
    if let Some(e) = error {
        return Err(e);
    }
    println!(
        "done orbit mode={name} grids={grids} leaves={leaves} found={found} elapsed_ms={}",
        time.elapsed().as_millis()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_disconnected_cycles_and_wrong_tail_multiplicity() {
        let x: Vec<Q> = (0..4).map(Q::from).collect();
        let opts = Options {
            degree: 3,
            budget: 100,
            width: 4,
            trials: 1,
            seed: 1,
            skip_trials: 0,
        };
        let cycle = Engine::new(x.clone(), Kind::Cycle, &opts).unwrap();
        assert!(cycle.accept(&[1, 0, 3, 2], 0).is_none());
        assert!(cycle.accept(&[1, 2, 3, 0], 0).is_some());
        let tail = Engine::new(x, Kind::Tail, &opts).unwrap();
        assert!(tail.accept(&[1, 3, 3, 3], 0).is_none());
        assert!(tail.accept(&[1, 2, 3, 3], 0).is_some());
    }

    #[test]
    fn residue_classes_must_have_equal_cycle_sizes() {
        let grid: Vec<Q> = (0..18).map(Q::from).collect();
        assert!(!admissible_cycle_residues(&grid, Kind::Cycle, 16));
        let grid: Vec<Q> = (0..17).map(Q::from).collect();
        assert!(admissible_cycle_residues(&grid, Kind::Cycle, 16));
    }
}
