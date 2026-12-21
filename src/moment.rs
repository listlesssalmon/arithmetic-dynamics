//! Fixed-support assignment kernel ported from arithmetic-dynamics/src/orbit.rs.
use crate::{
    Result,
    arithmetic::{Q, Z},
    polynomial::Polynomial,
    require,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};
const PRIME: i64 = 4_294_967_291;
const LEGACY_MAX: usize = 24;
pub(crate) const MAX: usize = 31;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cycle,
    Odd,
    Tail,
}
pub struct Options {
    pub collector: Option<crate::collection::Shared>,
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
pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub(crate) fn shuffle<T>(&mut self, xs: &mut [T]) {
        for j in (1..xs.len()).rev() {
            xs.swap(j, (self.next() % (j as u64 + 1)) as usize);
        }
    }
}

#[derive(Clone)]
pub(crate) struct Engine {
    collector: Option<crate::collection::Shared>,
    seed: u64,
    x: Vec<Q>,
    degree: usize,
    kind: Kind,
    matrix: Arc<Matrix>,
    modulus: i64,
    allowed: [u32; MAX], // [source][target][vanishing moment]
    signed: bool,
    dimension: usize,
    budget: u64,
    leaves: u64,
}
impl Engine {
    pub(crate) fn build(x: Vec<Q>, kind: Kind, opts: &Options, exploratory: bool) -> Result<Self> {
        let limit = if exploratory { MAX } else { LEGACY_MAX };
        require(
            x.len() <= limit && x.iter().collect::<BTreeSet<_>>().len() == x.len(),
            format!("need distinct nodes, maximum {limit}"),
        )?;
        let signed = kind == Kind::Odd;
        if signed {
            require(
                opts.degree % 2 == 1 && x.iter().all(|q| q.sign() > 0),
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
        // A power of two keeps the wide fingerprint inexpensive. The exact
        // rows remain authoritative through final interpolation and verification.
        let modulus = if exploratory { 1 << 56 } else { PRIME };
        let weights = if exploratory && dimension == 1 {
            integer_magnitude_weights(&x)
        } else {
            None
        };
        let mut allowed = [u32::MAX; MAX];
        if let Some((nodes, weights)) = weights {
            allowed = sparse_residue_domains(&nodes, &weights);
            for (i, weight) in weights.iter().enumerate() {
                for (j, &target) in nodes.iter().enumerate() {
                    matrix[i][j][0] = weight.mul_i(target).modulo(modulus as u64) as i64;
                }
            }
        } else {
            for (m, row) in moment_rows(&points, dimension).iter().enumerate() {
                let products: Vec<_> = row
                    .iter()
                    .enumerate()
                    .flat_map(|(i, c)| {
                        let c = if signed { c / &x[i] } else { c.clone() };
                        x.iter().map(move |y| &c * y)
                    })
                    .collect();
                let ints = reduced_integer_row(&products);
                for (k, z) in ints.iter().enumerate() {
                    matrix[k / x.len()][k % x.len()][m] = z.modulo(modulus as u64) as i64;
                }
            }
        }
        Ok(Self {
            collector: opts.collector.clone(),
            seed: opts.seed,
            x,
            degree: opts.degree,
            kind,
            matrix: Arc::new(matrix),
            modulus,
            allowed,
            signed,
            dimension,
            budget: opts.budget,
            leaves: 0,
        })
    }

    fn accept_reporting(
        &self,
        arrows: &[usize],
        start: usize,
        verify_progress: &mut impl FnMut(u8) -> bool,
    ) -> Option<Vec<Q>> {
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
        if verify_progress(5) {
            return None;
        }
        let f = if self.collector.is_some() {
            let tail = self.kind == Kind::Tail;
            let last = if tail { path.last()? } else { path.first()? };
            let y = path
                .iter()
                .skip(1)
                .chain(std::iter::once(last))
                .cloned()
                .collect::<Vec<_>>();
            let f = Polynomial::interpolate(&path, &y).ok()?;
            if f.degree() != self.degree {
                return None;
            }
            f
        } else {
            ordered(self.degree, &path, self.kind == Kind::Tail).ok()?
        };
        let verified = self.collector.as_ref().is_none_or(|c| {
            c.lock().unwrap().visit(
                f,
                &path,
                self.kind == Kind::Tail,
                if self.signed { "odd" } else { "general" },
                serde_json::json!({"support":self.x,"seed":self.seed}),
            )
        });
        verify_progress(4);
        if !verified {
            return None;
        }
        Some(path)
    }

    fn join_reporting(
        &mut self,
        fixed: &[usize],
        active: &[usize],
        available: u32,
        start: usize,
        components: Option<&[usize; MAX]>,
        report: &mut impl FnMut(u8, u64) -> bool,
    ) -> (Option<Vec<Q>>, bool) {
        match self.dimension {
            0 => self.join_rows::<0>(fixed, active, available, start, components, report),
            1 => self.join_rows::<1>(fixed, active, available, start, components, report),
            2 => self.join_rows::<2>(fixed, active, available, start, components, report),
            3 => self.join_rows::<3>(fixed, active, available, start, components, report),
            4 => self.join_rows::<4>(fixed, active, available, start, components, report),
            _ => self.join_rows::<MAX>(fixed, active, available, start, components, report),
        }
    }

    fn join_rows<const K: usize>(
        &mut self,
        fixed: &[usize],
        active: &[usize],
        available: u32,
        start: usize,
        components: Option<&[usize; MAX]>,
        report: &mut impl FnMut(u8, u64) -> bool,
    ) -> (Option<Vec<Q>>, bool) {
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
        // Reuse one table allocation across partitions. The linked lists
        // retain all assignments with the same fingerprint.
        let mut table = HashMap::<[u64; K], usize>::new();
        let mut codes = Vec::<u128>::new();
        let mut previous_codes = Vec::<usize>::new();
        let mut sub = available;
        loop {
            if sub.count_ones() as usize == midpoint {
                if report(3, self.leaves) {
                    return (None, false);
                }
                table.clear();
                codes.clear();
                previous_codes.clear();
                let mut sums = [0; MAX];
                let mut leaves = 0;
                let stopped = walk(
                    &self.matrix,
                    lhs,
                    sub,
                    self.signed,
                    components,
                    &self.allowed,
                    &mut [MAX; MAX],
                    &mut sums,
                    0,
                    &mut leaves,
                    self.budget - self.leaves,
                    &mut |s, packed, count| {
                        if count & 4095 == 0 && report(3, self.leaves + count) {
                            return true;
                        }
                        let previous =
                            table.insert(key(s, &[0; MAX], false, self.modulus), codes.len());
                        codes.push(packed);
                        previous_codes.push(previous.unwrap_or(usize::MAX));
                        false
                    },
                );
                self.leaves += leaves;
                if stopped || report(4, self.leaves) {
                    return (None, false);
                }
                let mut found = None;
                let mut leaves = 0;
                let stopped = walk(
                    &self.matrix,
                    rhs,
                    available ^ sub,
                    self.signed,
                    components,
                    &self.allowed,
                    &mut [MAX; MAX],
                    &mut sums,
                    0,
                    &mut leaves,
                    self.budget - self.leaves,
                    &mut |s, packed, count| {
                        if count & 4095 == 0 && report(4, self.leaves + count) {
                            return true;
                        }
                        let mut next = table.get(&key(s, &need, true, self.modulus)).copied();
                        if next.is_none() {
                            return false;
                        }
                        let mut arrows = fixed.to_vec();
                        decode(&mut arrows, rhs, packed);
                        let mut collisions = 0usize;
                        while let Some(i) = next {
                            collisions += 1;
                            if collisions & 4095 == 0 && report(4, self.leaves + count) {
                                return true;
                            }
                            let left = codes[i];
                            let previous = previous_codes[i];
                            next = (previous != usize::MAX).then_some(previous);
                            decode(&mut arrows, lhs, left);
                            if let Some(path) =
                                self.accept_reporting(&arrows, start, &mut |phase| {
                                    report(phase, self.leaves + count)
                                })
                            {
                                found = Some(path);
                                return true;
                            }
                        }
                        false
                    },
                );
                self.leaves += leaves;
                if stopped {
                    return (found, false);
                }
            }
            if sub == 0 {
                break;
            }
            sub = (sub - 1) & available;
        }
        (None, true)
    }
}
/// On {1,...,m}, the weight 1/(i*prod(i²-j²)) is proportional to
/// (-1)^(m-i) i binom(2m,m-i). Deleting nodes multiplies by their factors.
fn integer_magnitude_weights(x: &[Q]) -> Option<(Vec<i64>, Vec<Z>)> {
    let nodes: Vec<_> = x
        .iter()
        .map(|q| (q.is_integer()).then(|| q.to_i64()).flatten())
        .collect::<Option<_>>()?;
    let m = *nodes.last()?;
    if m > 64 || m > nodes.len() as i64 + 8 {
        return None;
    }
    let mut choose = Z::from(1);
    let mut weights = Vec::with_capacity(nodes.len());
    let missing: Vec<_> = (1..=m).filter(|i| !nodes.contains(i)).collect();
    for k in 0..m {
        let i = m - k;
        if nodes.contains(&i) {
            let factor = if k % 2 == 0 { i } else { -i };
            let weight = missing
                .iter()
                .fold(choose.mul_i(factor), |w, j| w.mul_i(i * i - j * j));
            weights.push(weight);
        }
        choose = &choose.mul_i(2 * m - k) / &Z::from(k + 1);
    }
    weights.reverse();
    let gcd = weights.iter().fold(Z::zero(), |g, w| g.gcd(w));
    for w in &mut weights {
        *w = &*w / &gcd;
    }
    Some((nodes, weights))
}

/// If only a few weights survive modulo p^k, enumerate the possible
/// distinct targets just for those sources to restrict their arrow domains.
fn sparse_residue_domains(nodes: &[i64], weights: &[Z]) -> [u32; MAX] {
    let full = (1u32 << nodes.len()) - 1;
    let mut allowed = [full; MAX];
    for p in RESIDUE_PRIMES {
        for modulus in [p, p * p, p * p * p] {
            let sources: Vec<_> = weights
                .iter()
                .enumerate()
                .filter_map(|(i, w)| {
                    let residue = w.modulo(modulus) as i64;
                    (residue != 0).then_some((i, residue))
                })
                .take(4)
                .collect();
            if sources.is_empty() || sources.len() > 3 {
                continue;
            }
            let mut domains = [0; 3];
            sparse_targets(
                nodes,
                &sources,
                &allowed,
                modulus as i64,
                full,
                0,
                &mut domains,
            );
            for (j, (i, _)) in sources.iter().enumerate() {
                allowed[*i] &= domains[j];
            }
        }
    }
    allowed
}

fn sparse_targets(
    nodes: &[i64],
    sources: &[(usize, i64)],
    allowed: &[u32; MAX],
    modulus: i64,
    available: u32,
    sum: i64,
    domains: &mut [u32],
) -> bool {
    let Some((&(source, weight), rest)) = sources.split_first() else {
        return sum.rem_euclid(modulus) == 0;
    };
    let (domain, tail) = domains.split_first_mut().unwrap();
    let mut found = false;
    for target in bits(available & allowed[source] & !(1 << source)) {
        let term = weight * nodes[target];
        let available = available ^ (1 << target);
        let positive = sparse_targets(nodes, rest, allowed, modulus, available, sum + term, tail);
        let negative = sparse_targets(nodes, rest, allowed, modulus, available, sum - term, tail);
        if positive || negative {
            found = true;
            *domain |= 1 << target;
        }
    }
    found
}

impl Engine {
    pub(crate) fn has_empty_domain(&self) -> bool {
        self.allowed[..self.x.len()].contains(&0)
    }

    pub(crate) fn odd_trial(
        &mut self,
        width: usize,
        seed: u64,
        budget: u64,
        trial: usize,
        report: &mut impl FnMut(u8, u64) -> bool,
    ) -> Outcome {
        self.budget = budget;
        self.leaves = 0;
        let n = self.x.len();
        let mut rng = Rng(seed);
        let mut path = range(n);
        let mut fixed = vec![0; n];
        let mut active = path.clone();
        let mut available = (1u32 << n) - 1;
        if width < n {
            magnitude_cycle(&mut path, &mut rng, trial);
            for (&source, &target) in path.iter().zip(path.iter().cycle().skip(1)) {
                fixed[source] = target;
            }
            rng.shuffle(&mut active);
            // Free a disallowed base arrow before freezing any valid arrows.
            active.sort_by_key(|&i| self.allowed[i] & (1 << fixed[i]) != 0);
            active.truncate(width);
            if (0..n).any(|i| !active.contains(&i) && self.allowed[i] & (1 << fixed[i]) == 0) {
                return Outcome {
                    leaves: 0,
                    trials: 1,
                    exhausted: true,
                    certificate: None,
                };
            }
            available = active.iter().fold(0, |mask, &i| mask | (1 << fixed[i]));
            for (i, target) in fixed.iter_mut().enumerate() {
                if !active.contains(&i) && rng.next() & 1 != 0 {
                    *target |= 32;
                }
            }
        }
        // Fixed arrows form disjoint paths. Map each available target to the
        // free source at the end of its path. A closed component in either
        // half is a proper subcycle and cannot be part of the requested orbit.
        let mut components = [MAX; MAX];
        let active_mask = active.iter().fold(0u32, |mask, &i| mask | (1 << i));
        for target in bits(available) {
            let mut end = target;
            while active_mask & (1 << end) == 0 {
                end = fixed[end] & 31;
            }
            components[target] = end;
        }
        let (certificate, exhausted) =
            self.join_reporting(&fixed, &active, available, 0, Some(&components), report);
        let cancelled = report(4, self.leaves);
        Outcome {
            leaves: self.leaves,
            trials: 1,
            exhausted: exhausted && !cancelled,
            certificate,
        }
    }
}

fn magnitude_cycle(path: &mut [usize], rng: &mut Rng, trial: usize) {
    let n = path.len();
    match trial % 4 {
        0 => {
            // Retain almost all nearest-neighbour arrows.
            if rng.next() & 1 != 0 {
                path.reverse();
            }
            let i = (rng.next() % (n - 1) as u64) as usize;
            path.swap(i, i + 1);
        }
        1 => {
            let step = 1 + (rng.next() % (n - 1) as u64) as usize;
            if (1..n).all(|i| i * step % n != 0) {
                for (i, target) in path.iter_mut().enumerate() {
                    *target = i * step % n;
                }
            } else {
                rng.shuffle(path);
            }
        }
        _ => rng.shuffle(path),
    }
}

impl Engine {
    /// Enumerate all sign assignments on a single magnitude cycle by
    /// joining two Gray-code subset walks. Net sign must be negative.
    pub(crate) fn odd_sign_trial(
        &self,
        seed: u64,
        budget: u64,
        trial: usize,
        report: &mut impl FnMut(u8, u64) -> bool,
    ) -> Outcome {
        let n = self.x.len();
        let mut path = range(n);
        if trial > 1 {
            magnitude_cycle(&mut path, &mut Rng(seed), trial - 1);
        }
        let mut arrows = vec![0; n];
        for (&source, &target) in path.iter().zip(path.iter().cycle().skip(1)) {
            arrows[source] = target;
        }
        let values: Vec<_> = arrows
            .iter()
            .enumerate()
            .map(|(i, &j)| self.matrix[i][j][0])
            .collect();
        let mid = n / 2;
        let (left, right) = values.split_at(mid);
        let mut table = HashMap::<u64, u32>::new();
        let mut previous = vec![u32::MAX; 1 << left.len()];
        let mask = self.modulus - 1;
        let mut leaves = 0;
        let mut hit = None;
        let stopped = gray_signs(left, 3, &mut leaves, budget, report, |sum, code, _, _| {
            let key = (((sum & mask) as u64) << 1) | u64::from(code.count_ones() & 1);
            if let Some(old) = table.insert(key, code) {
                previous[code as usize] = old;
            }
            false
        });
        let stopped = stopped
            || gray_signs(
                right,
                4,
                &mut leaves,
                budget,
                report,
                |sum, code, count, report| {
                    let key =
                        (((-sum & mask) as u64) << 1) | u64::from(1 ^ (code.count_ones() & 1));
                    let Some(&first) = table.get(&key) else {
                        return false;
                    };
                    let mut left = first;
                    while left != u32::MAX {
                        let signs = left | (code << mid);
                        for (i, arrow) in arrows.iter_mut().enumerate() {
                            *arrow = (*arrow & 31) | ((((signs >> i) & 1) as usize) << 5);
                        }
                        hit = self.accept_reporting(&arrows, 0, &mut |phase| report(phase, count));
                        if hit.is_some() || report(4, count) {
                            return true;
                        }
                        left = previous[left as usize];
                    }
                    false
                },
            );
        report(4, leaves);
        Outcome {
            leaves,
            trials: 1,
            exhausted: !stopped,
            certificate: hit,
        }
    }
}

fn gray_signs<F: FnMut(u8, u64) -> bool>(
    values: &[i64],
    phase: u8,
    leaves: &mut u64,
    budget: u64,
    report: &mut F,
    mut visit: impl FnMut(i64, u32, u64, &mut F) -> bool,
) -> bool {
    let mut sum: i64 = values.iter().sum();
    let mut code = 0;
    for index in 0u32..1 << values.len() {
        if *leaves == budget || (index & 4095 == 0 && report(phase, *leaves)) {
            return true;
        }
        if index != 0 {
            let bit = index.trailing_zeros();
            code ^= 1 << bit;
            let delta = 2 * values[bit as usize];
            sum += if code & (1 << bit) == 0 {
                delta
            } else {
                -delta
            };
        }
        *leaves += 1;
        if visit(sum, code, *leaves, report) {
            return true;
        }
    }
    false
}

fn odd_residue_sieve(x: &[Q], degree: usize) -> bool {
    const PRIMES: [u64; 19] = [
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67,
    ];
    if !admissible_cycle_residues(x, Kind::Odd, degree) {
        return false;
    }
    for p in PRIMES {
        // Unit x with distinct x² mod p give a unit Vandermonde for g
        // in f(x)=x*g(x²), so all coefficients of f are p-integral.
        if (p - 1) / 2 <= (degree / 2) as u64 || x.iter().any(|a| a.denominator().modulo(p) == 0) {
            continue;
        }
        let mut squares = BTreeSet::new();
        for a in x {
            let (n, d) = (a.numerator().modulo(p), a.denominator().modulo(p));
            let r = (1..p).find(|r| r * d % p == n).unwrap_or(0);
            if r != 0 {
                squares.insert(r * r % p);
            }
        }
        if squares.len() <= degree / 2 {
            continue;
        }
        // An integral polynomial induces a cycle modulo every p^k.
        // Projection from a single rational cycle has equal-sized fibres.
        for modulus in [p, p * p] {
            let mut residues = Vec::with_capacity(2 * x.len());
            for a in x {
                let (n, d) = (
                    a.numerator().modulo(modulus),
                    a.denominator().modulo(modulus),
                );
                let r = (0..modulus).find(|r| r * d % modulus == n).unwrap();
                residues.extend([r, (modulus - r) % modulus]);
            }
            residues.sort_unstable();
            let mut counts = residues.chunk_by(|a, b| a == b).map(<[_]>::len);
            let first = counts.next().unwrap();
            if !counts.all(|n| n == first) {
                return false;
            }
            if first == 1 {
                break; // Higher powers remain distinct.
            }
        }
    }
    true
}

pub fn signed(
    mut x: Vec<Q>,
    cfg: &Options,
    workers: usize,
    trial_limit: u64,
    report: &mut (impl FnMut(u8, u64) -> bool + Send),
) -> Result<Outcome> {
    x.sort();
    require(
        x.iter().all(|q| q.sign() > 0) && x.windows(2).all(|w| w[0] != w[1]),
        "need distinct positive magnitudes",
    )?;
    let mut out = Outcome {
        leaves: 0,
        trials: 0,
        certificate: None,
        exhausted: false,
    };
    if !odd_residue_sieve(&x, cfg.degree) {
        out.exhausted = true;
        return Ok(out);
    }
    let n = x.len();
    let engine = Engine::build(x, Kind::Odd, cfg, true)?;
    if engine.has_empty_domain() {
        out.exhausted = true;
        return Ok(out);
    }
    let mut rng = Rng(cfg.seed);
    let report = std::sync::Mutex::new(report);
    while out.trials < cfg.trials && out.leaves < cfg.budget {
        let jobs = workers
            .min(cfg.trials - out.trials)
            .min((cfg.budget - out.leaves) as usize);
        let cap = ((cfg.budget - out.leaves) / jobs as u64).min(trial_limit);
        let used = out.leaves;
        if (report.lock().unwrap())(4, used) {
            break;
        }
        let results = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for j in 0..jobs {
                let trial = out.trials + j;
                let seed = rng.next();
                let mut local = engine.clone();
                let callback = &report;
                let mut job = move || {
                    let mut tick = |p, l| (callback.lock().unwrap())(p, used + l);
                    let signs = local.dimension == 1 && n > 10 && trial % 3 == 0;
                    let result = if signs {
                        local.odd_sign_trial(seed, cap, trial, &mut tick)
                    } else {
                        local.odd_trial(cfg.width.min(n), seed, cap, trial, &mut tick)
                    };
                    (result, !signs && cfg.width >= n)
                };
                if jobs == 1 {
                    return vec![job()];
                }
                handles.push(scope.spawn(job));
            }
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for (result, full) in results {
            out.leaves += result.leaves;
            out.trials += 1;
            if out.certificate.is_none() {
                out.certificate = result.certificate
            }
            out.exhausted |= full && result.exhausted;
        }
        if out.exhausted || out.certificate.is_some() {
            break;
        }
    }
    Ok(out)
}
fn key<const K: usize>(
    s: &[i64; MAX],
    need: &[i64; MAX],
    opposite: bool,
    modulus: i64,
) -> [u64; K] {
    std::array::from_fn(|i| {
        let x = if opposite { need[i] - s[i] } else { s[i] };
        if modulus == PRIME {
            x.rem_euclid(PRIME) as u64
        } else {
            (x & (modulus - 1)) as u64
        }
    })
}
fn decode(arrows: &mut [usize], nodes: &[usize], mut code: u128) {
    for &i in nodes.iter().rev() {
        arrows[i] = (code & 63) as usize;
        code >>= 6;
    }
}
#[allow(clippy::too_many_arguments)] // Mutable recursion state is reused across leaves.
fn walk(
    m: &Matrix,
    nodes: &[usize],
    mask: u32,
    signed: bool,
    components: Option<&[usize; MAX]>,
    allowed: &[u32; MAX],
    successors: &mut [usize; MAX],
    sums: &mut [i64; MAX],
    packed: u128,
    leaves: &mut u64,
    budget: u64,
    visit: &mut impl FnMut(&[i64; MAX], u128, u64) -> bool,
) -> bool {
    let Some((&i, rest)) = nodes.split_first() else {
        if *leaves >= budget {
            return true;
        }
        *leaves += 1;
        return visit(sums, packed, *leaves);
    };
    for j in bits(mask & allowed[i]) {
        if i == j {
            continue;
        } // full cycle / nonterminal tail / single cycle on magnitudes
        if let Some(components) = components {
            let destination = components[j];
            let mut end = destination;
            while end != i && successors[end] != MAX {
                end = successors[end];
            }
            if end == i {
                continue;
            }
            successors[i] = destination;
        }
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
                components,
                allowed,
                successors,
                sums,
                (packed << 6) | ((j | (neg * 32)) as u128),
                leaves,
                budget,
                visit,
            );
            for (s, v) in sums.iter_mut().zip(values) {
                *s -= sign * v;
            }
            if stop {
                successors[i] = MAX;
                return true;
            }
        }
        successors[i] = MAX;
    }
    false
}

const RESIDUE_PRIMES: [u64; 19] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67,
];

/// The d+1 distinct residue case certifies that the interpolant is p-integral.
fn residue_classes(x: &[Q], p: u64, d: usize) -> Option<BTreeMap<u64, Vec<usize>>> {
    if p <= d as u64 || x.iter().any(|a| a.denominator().modulo(p) == 0) {
        return None;
    }
    let mut classes = BTreeMap::<u64, Vec<usize>>::new();
    for (i, a) in x.iter().enumerate() {
        let (n, d) = (a.numerator().modulo(p), a.denominator().modulo(p));
        let y = (0..p).find(|y| y * d % p == n).unwrap();
        classes.entry(y).or_default().push(i);
    }
    (classes.len() > d).then_some(classes)
}

/// Equal residues have equal successor residues. On a single cycle the
/// induced orbit visits each occupied residue class equally often.
pub(crate) fn admissible_cycle_residues(x: &[Q], kind: Kind, d: usize) -> bool {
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

pub fn search(
    mut x: Vec<Q>,
    kind: Kind,
    opts: &Options,
    report: &mut impl FnMut(u8, u64) -> bool,
) -> Result<Outcome> {
    x.sort();
    let mut engine = Engine::build(x, kind, opts, false)?;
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
            hit = engine
                .join_reporting(&fixed, &range(n), full, 0, None, report)
                .0;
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
                    hit = engine
                        .join_reporting(&fixed, &active, full ^ (1 << start), start, None, report)
                        .0;
                    if hit.is_some() || report(4, engine.leaves) || engine.leaves >= opts.budget {
                        break 'starts;
                    }
                }
            }
        }
    } else {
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
            let available = active.iter().fold(0, |m, &i| m | (1 << fixed[i]));
            if engine.signed {
                // Only the frozen arrows need sampled signs. The join tries
                // both signs for each active arrow and checks the full orbit.
                for (i, target) in fixed.iter_mut().enumerate() {
                    if !active.contains(&i) && rng.next() & 1 != 0 {
                        *target |= 32;
                    }
                }
            }
            if trial < opts.skip_trials {
                continue;
            }
            trials += 1;
            hit = engine
                .join_reporting(&fixed, &active, available, path[0], None, report)
                .0;
            if hit.is_some() || report(4, engine.leaves) || engine.leaves >= opts.budget {
                break;
            }
        }
    }
    Ok(Outcome {
        leaves: engine.leaves,
        trials,
        exhausted: exhaustive
            && !report(4, engine.leaves)
            && hit.is_none()
            && engine.leaves < opts.budget,
        certificate: hit,
    })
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
pub fn clear(p: &[Q]) -> (Vec<Z>, Z) {
    let d = p.iter().fold(Z::from(1), |d, v| d.lcm(&v.denominator()));
    (
        p.iter()
            .map(|v| &v.numerator() * &(&d / &v.denominator()))
            .collect(),
        d,
    )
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

pub fn ordered(degree: usize, points: &[Q], tail: bool) -> Result<Polynomial> {
    let last = if tail { points.last() } else { points.first() }.ok_or("empty orbit")?;
    let y: Vec<_> = points
        .iter()
        .skip(1)
        .chain(std::iter::once(last))
        .cloned()
        .collect();
    let f = Polynomial::interpolate(points, &y)?;
    require(
        f.degree() == degree && points.iter().zip(y).all(|(x, y)| f.eval(x) == y),
        "incorrect degree or arrow",
    )?;
    Ok(f)
}

#[cfg(test)]
mod collision_tests {
    use super::*;

    #[test]
    fn single_bucket_agrees_with_exhaustive_orbit_orderings() {
        // Force every fingerprint into one bucket. Exhaustively order the
        // remaining four nodes after anchoring the cycle at zero.
        for last in 4..=12 {
            let nodes: Vec<Q> = [0, 1, 2, 3, last].into_iter().map(Q::from).collect();
            let mut expected = false;
            for a in 1..5 {
                for b in 1..5 {
                    for c in 1..5 {
                        for d in 1..5 {
                            let order = [0, a, b, c, d];
                            if order.into_iter().collect::<BTreeSet<_>>().len() == 5 {
                                let path = order.map(|i| nodes[i].clone());
                                expected |= ordered(3, &path, false).is_ok();
                            }
                        }
                    }
                }
            }
            let options = Options {
                collector: None,
                degree: 3,
                width: 5,
                seed: 1,
                trials: 1,
                skip_trials: 0,
                budget: 100000,
            };
            let mut engine = Engine::build(nodes, Kind::Cycle, &options, false).unwrap();
            engine.modulus = 1;
            let (hit, finished) =
                engine.join_reporting(&[0; 5], &range(5), 31, 0, None, &mut |_, _| false);
            assert_eq!(hit.is_some(), expected);
            assert!(expected || finished);
        }
    }
}
