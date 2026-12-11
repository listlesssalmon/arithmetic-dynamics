use crate::{
    data,
    exact::Q,
    graph,
    math::{self, Poly, Result, require},
};
use std::time::Instant;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

pub struct Config {
    pub degree: usize,
    pub bound: i64,
    pub denominator: i64,
    pub budget: usize,
    pub grid: usize,
    pub minimum: usize,
    pub start: usize,
    pub top: usize,
    pub invariant_fallback: bool,
}
pub struct Run<'a> {
    pub kind: &'a str,
    pub level: usize,
    pub settings: &'a Config,
    pub tried: usize,
    pub checked: usize,
    pub grid_skipped: usize,
    pub sample_skipped: usize,
    pub exceptional: usize,
    pub best: usize,
    best_complete: bool,
    pub time: Instant,
    ranking: Vec<(usize, Poly, graph::Graph)>,
}
impl<'a> Run<'a> {
    pub fn new(kind: &'a str, level: usize, settings: &'a Config) -> Self {
        println!(
            "run mode={kind} level={level} degree={} bound={} denominator={} budget={} grid={} start={} minimum={} top={} threads=1",
            settings.degree,
            settings.bound,
            settings.denominator,
            settings.budget,
            settings.grid,
            settings.start,
            settings.minimum,
            settings.top
        );
        Self {
            kind,
            level,
            settings,
            tried: 0,
            checked: 0,
            grid_skipped: 0,
            sample_skipped: 0,
            exceptional: 0,
            best: 0,
            best_complete: false,
            time: Instant::now(),
            ranking: Vec::new(),
        }
    }
    pub fn step(&mut self) -> bool {
        self.tried += 1;
        if self.tried % 10_000 == 0 {
            eprintln!(
                "{} candidate {} verified {}",
                self.kind, self.tried, self.checked
            );
        }
        self.tried > self.settings.start && self.tried - self.settings.start <= self.settings.budget
    }
    pub fn stopped(&self) -> bool {
        self.tried > self.settings.start && self.tried - self.settings.start >= self.settings.budget
    }
    pub fn check(&mut self, f: &Poly) -> Result<()> {
        self.check_with_points(f, &[])
    }
    pub fn check_with_points(&mut self, f: &Poly, known: &[Q]) -> Result<()> {
        let answer = match graph::enumerate(f, None, self.settings.grid, true) {
            Ok(g) => g,
            Err(e) if e.starts_with("grid") || e.starts_with("escape radius") => {
                self.grid_skipped += 1;
                if self.settings.invariant_fallback && !known.is_empty() {
                    let lower = known.len() + 1;
                    if lower >= self.settings.minimum && lower > self.best {
                        require(
                            math::invariant_set(f, known),
                            "construction supplied a non-invariant point set",
                        )?;
                        self.best = lower;
                        self.best_complete = false;
                        println!(
                            "{}",
                            serde_json::json!({
                                "mode":self.kind, "level":self.level, "degree":f.len()-1, "lower_bound":lower,
                                "coefficients":f.iter().map(ToString::to_string).collect::<Vec<_>>(),
                                "invariant_points":known.iter().map(ToString::to_string).collect::<Vec<_>>(),
                                "candidate":self.tried, "work":self.work(),
                            })
                        );
                    }
                }
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        self.checked += 1;
        let count = answer.count();
        if count >= self.settings.minimum && (count, true) > (self.best, self.best_complete) {
            self.best = count;
            self.best_complete = true;
            self.emit(f, &answer, self.tried, 0);
        }
        if count >= self.settings.minimum && self.settings.top > 0 {
            self.ranking.push((self.tried, f.clone(), answer));
            self.ranking
                .sort_by_key(|(i, _, g)| (Reverse(g.count()), *i));
            self.ranking.truncate(self.settings.top);
        }
        Ok(())
    }
    fn work(&self) -> serde_json::Value {
        serde_json::json!({"visited":self.tried, "exact_graphs":self.checked, "grid_skips":self.grid_skipped,
                           "sample_skips":self.sample_skipped, "exceptional":self.exceptional})
    }
    fn emit(&self, f: &Poly, answer: &graph::Graph, candidate: usize, rank: usize) {
        println!(
            "{}",
            serde_json::json!({
                "mode":self.kind, "level":self.level, "degree":f.len()-1,
                "count": answer.count(), "period":answer.period, "tail":answer.tail,
                "radius":answer.radius, "grid_size":answer.grid,
                "coefficients":f.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "finite_points":answer.points.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "candidate":candidate,"rank":rank,"verified":true,"elapsed_ms":self.time.elapsed().as_millis(),
                "work":self.work()
            })
        );
    }
    pub fn summary(&self) {
        for (i, (candidate, f, g)) in self.ranking.iter().enumerate() {
            self.emit(f, g, *candidate, i + 1);
        }
        println!(
            "done mode={} visited={} exact_graphs={} grid_skips={} sample_skips={} exceptional={} reported_best={} elapsed_ms={}",
            self.kind,
            self.tried,
            self.checked,
            self.grid_skipped,
            self.sample_skipped,
            self.exceptional,
            self.best,
            self.time.elapsed().as_millis()
        );
    }
}

pub fn combinations<T: Clone>(values: &[T], k: usize, mut visit: impl FnMut(&[T]) -> bool) {
    if k > values.len() {
        return;
    }
    let mut i: Vec<_> = (0..k).collect();
    loop {
        let row: Vec<_> = i.iter().map(|&j| values[j].clone()).collect();
        if !visit(&row) {
            break;
        }
        let Some(j) = (0..k).rev().find(|&j| i[j] < values.len() - k + j) else {
            break;
        };
        i[j] += 1;
        for l in j + 1..k {
            i[l] = i[l - 1] + 1;
        }
    }
}
pub fn bounded_points(h: i64, q: i64) -> Vec<Q> {
    let mut points = BTreeSet::new();
    for b in 1..=q {
        for a in -h..=h {
            points.insert(&Q::from(a) / &Q::from(b));
        }
    }
    points.into_iter().collect()
}

pub fn pairs(
    d: usize,
    supplied: Option<(&str, &str)>,
    extra: bool,
) -> Result<Vec<(Vec<Q>, Vec<Q>)>> {
    if let Some((a, b)) = supplied {
        return Ok(vec![(math::rationals(a)?, math::rationals(b)?)]);
    }
    let mut pairs = Vec::new();
    for row in data::rows(data::PAIRS).chain(data::rows(if extra { data::EXTRA } else { "" })) {
        if d == 0 || row[0].parse() == Ok(d) {
            pairs.push((math::rationals(row[1])?, math::rationals(row[2])?));
        }
    }
    Ok(pairs)
}

pub fn pte(run: &mut Run, pairs: &[(Vec<Q>, Vec<Q>)]) -> Result<()> {
    for (a, b) in pairs {
        let (p, k) = math::pte(a, b)?;
        require(
            run.settings.degree == 0 || p.len() - 1 == run.settings.degree,
            "wrong PTE size",
        )?;
        let points: Vec<_> = a.iter().chain(b).cloned().collect();
        for u in &points {
            for v in &points {
                if u == v {
                    continue;
                }
                if run.stopped() {
                    return Ok(());
                }
                if run.step() {
                    run.check_with_points(&math::affine(&p, &(&(v - u) / &k), u), &points)?;
                }
            }
        }
    }
    Ok(())
}

pub fn normalise(p: &Poly, fibre_sets: &[Vec<Q>], run: &mut Run) -> Result<()> {
    require(
        fibre_sets.len() >= 2 && fibre_sets.iter().all(|s| !s.is_empty()),
        "need at least two nonempty fibres",
    )?;
    let flat: Vec<_> = fibre_sets.iter().flatten().cloned().collect();
    require(math::distinct(&flat), "repeated fibre points")?;
    let levels: Vec<_> = fibre_sets.iter().map(|s| math::eval(p, &s[0])).collect();
    require(
        math::distinct(&levels)
            && fibre_sets
                .iter()
                .zip(&levels)
                .all(|(s, y)| s.iter().all(|x| math::eval(p, x) == *y)),
        "not distinct constant fibres",
    )?;
    let targets: BTreeSet<_> = flat.iter().collect();
    let diff = &levels[1] - &levels[0];
    for u in &flat {
        for v in &flat {
            if u == v {
                continue;
            }
            if run.stopped() {
                return Ok(());
            }
            if !run.step() {
                continue;
            }
            let slope = &(v - u) / &diff;
            let offset = u - &(&slope * &levels[0]);
            if levels[2..]
                .iter()
                .all(|c| targets.contains(&(&(&slope * c) + &offset)))
            {
                run.check_with_points(&math::affine(p, &slope, &offset), &flat)?;
            }
        }
    }
    Ok(())
}
fn symmetric(values: &[i64]) -> Vec<Q> {
    values
        .iter()
        .flat_map(|&r| [Q::from(-r), Q::from(r)])
        .collect()
}

pub fn multiple(run: &mut Run, norms: &[i64], fibres: usize, supplied: &[Vec<Q>]) -> Result<()> {
    let d = run.settings.degree;
    if supplied.len() >= 2 {
        require(
            supplied.iter().all(|s| s.len() == d),
            "full fibres must each have degree-many points",
        )?;
        return normalise(&math::roots(&supplied[0]), supplied, run);
    }
    let setup = Instant::now();
    let mut groups = BTreeMap::<ZKey, Vec<Vec<Q>>>::new();
    let h = run.settings.bound;
    match d {
        2 => {
            let roots = norms
                .iter()
                .copied()
                .map(|r| symmetric(&[r]))
                .collect::<Vec<_>>();
            if !roots.is_empty() {
                groups.insert(ZKey::Norm(0), roots);
            } else {
                groups.insert(ZKey::Norm(0), (1..=h).map(|r| symmetric(&[r])).collect());
            }
        }
        4 | 6 => {
            for a in 1..=h {
                for b in a + 1..=h {
                    let n = a * a + b * b + if d == 6 { a * b } else { 0 };
                    if !norms.is_empty() && !norms.contains(&n) {
                        continue;
                    }
                    let row = if d == 6 {
                        symmetric(&[a, b, a + b])
                    } else {
                        symmetric(&[a, b])
                    };
                    groups.entry(ZKey::Norm(n)).or_default().push(row);
                }
            }
        }
        _ => groups = moment_groups(d, h, run.settings.budget),
    }
    println!(
        "setup mode=multiple phase=fibre_groups elapsed_ms={} groups={}",
        setup.elapsed().as_millis(),
        groups.len()
    );
    for (key, g) in &groups {
        if g.len() < fibres {
            continue;
        }
        let mut error = None;
        combinations(g, fibres, |sets| {
            if run.stopped() {
                return false;
            }
            if !norms.is_empty() {
                println!("arithmetic input {key:?} with roots {:?}", sets);
            }
            error = normalise(&math::roots(&sets[0]), sets, run).err();
            error.is_none()
        });
        if let Some(e) = error {
            return Err(e);
        }
        if run.stopped() {
            break;
        }
    }
    Ok(())
}
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ZKey {
    Norm(i64),
    Moments(Vec<Q>),
}
fn moment_groups(d: usize, bound: i64, cap: usize) -> BTreeMap<ZKey, Vec<Vec<Q>>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    let mut n = 0;
    let inputs: Vec<Q> = (0..=bound).map(Q::from).collect();
    combinations(&inputs, d, |s| {
        if n >= cap {
            return false;
        }
        groups
            .entry(ZKey::Moments(math::powers(s, d - 1)))
            .or_default()
            .push(s.to_vec());
        n += 1;
        true
    });
    println!("scanned {n} root subsets (cap {cap})");
    groups
}
pub fn generate_pte(run: &mut Run) -> Result<()> {
    let groups = moment_groups(run.settings.degree, run.settings.bound, run.settings.budget);
    for g in groups.values().filter(|g| g.len() > 1) {
        let mut error = None;
        combinations(g, 2, |row| {
            error = pte(run, &[(row[0].clone(), row[1].clone())]).err();
            error.is_none() && !run.stopped()
        });
        if let Some(e) = error {
            return Err(e);
        }
        if run.stopped() {
            break;
        }
    }
    Ok(())
}

pub fn manuscript_partial(d: usize) -> Result<Vec<Q>> {
    let a: &[i64] = match d {
        7 => &[13, 23, 31],
        14 => &[2, 6, 9, 10, 13, 14, 18],
        15 => &[4, 7, 8, 11, 12, 15, 16],
        _ => return Err("supply --roots for this degree".into()),
    };
    let mut roots = symmetric(a);
    if d % 2 != 0 {
        roots.push(0.into());
    }
    Ok(roots)
}
pub fn partial(
    run: &mut Run,
    roots: &[Q],
    chosen: &[Q],
    inputs: &[Q],
    broad: bool,
    offsets: &[Q],
) -> Result<()> {
    require(
        roots.len() == run.settings.degree && math::distinct(roots),
        "invalid zero fibre",
    )?;
    let p = math::roots(roots);
    if !chosen.is_empty() {
        require(
            math::distinct(chosen) && chosen.len() < roots.len(),
            "invalid partial fibre",
        )?;
        let (h, rem) = math::div_monic(&p, &math::roots(chosen))?;
        require(
            math::degree(&rem) == Some(0),
            "chosen points do not have a common nonzero level",
        )?;
        println!(
            "partial remainder K={} residual={}",
            rem[0],
            data::json_list(&h)
        );
        return normalise(&p, &[roots.to_vec(), chosen.to_vec()], run);
    }
    let setup = Instant::now();
    let groups = graph::layers(&p, inputs);
    let values: Vec<_> = inputs.iter().map(|x| math::eval(&p, x)).collect();
    println!(
        "setup mode=partial phase=sample_levels elapsed_ms={} sample_points={} level_groups={}",
        setup.elapsed().as_millis(),
        inputs.len(),
        groups.len()
    );
    let mut seen = BTreeSet::new();
    let targets = if broad { inputs } else { roots };
    let bx = if offsets.is_empty() { roots } else { offsets };
    for b in bx {
        for (level, xs) in &groups {
            if level.is_zero() {
                continue;
            }
            let mut choices = targets.to_vec();
            // f(x)=±x discovers extra fixed points and two-cycles in odd models.
            for x in xs {
                choices.extend([x.clone(), -x]);
            }
            for y in &choices {
                let scale = &(y - b) / level;
                if scale.is_zero() || !seen.insert((b.clone(), scale.clone())) {
                    continue;
                }
                if run.stopped() {
                    return Ok(());
                }
                if !run.step() {
                    continue;
                }
                let arrows: Vec<_> = values
                    .iter()
                    .map(|value| {
                        let y = &(value * &scale) + b;
                        inputs.binary_search(&y).ok()
                    })
                    .collect();
                let surviving = graph::classify(&arrows);
                let local = surviving.iter().filter(|x| x.is_some()).count() + 1;
                // Lower-bound trigger only. Other candidates may have extra points outside the sample.
                if local >= run.settings.minimum.max(1) {
                    let known: Vec<_> = if run.settings.invariant_fallback {
                        inputs
                            .iter()
                            .zip(surviving)
                            .filter_map(|(x, state)| state.map(|_| x.clone()))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    run.check_with_points(&math::affine(&p, &scale, b), &known)?;
                } else {
                    run.sample_skipped += 1;
                }
            }
        }
    }
    Ok(())
}

pub fn lifts(
    run: &mut Run,
    a: &[Q],
    b: &[Q],
    points: &[Q],
    direct: &[Q],
    only_root: Option<&Q>,
) -> Result<()> {
    let p = math::roots(a);
    require(!b.is_empty(), "lift needs nonzero-level points")?;
    let k = math::eval(&p, &b[0]);
    require(
        !k.is_zero() && b.iter().all(|x| math::eval(&p, x) == k),
        "invalid lift level",
    )?;
    let setup = Instant::now();
    let mut params = BTreeMap::<Q, Option<(&Q, &Q)>>::new();
    for t in direct {
        params.insert(t.clone(), None);
    }
    for u in points {
        for root in a.iter().filter(|a| only_root.is_none_or(|r| r == *a)) {
            if let Ok(t) = math::lift_parameter(&p, &k, u, root) {
                params.insert(t, Some((u, root)));
            }
        }
    }
    println!(
        "setup mode=lift phase=parameters elapsed_ms={} u_inputs={} parameters={}",
        setup.elapsed().as_millis(),
        points.len(),
        params.len()
    );
    for (t, extra) in params {
        if run.stopped() {
            break;
        }
        if !run.step() {
            continue;
        }
        let Ok((f, points)) = math::lift_at(&p, &k, a, b, &t, extra) else {
            run.exceptional += 1;
            continue;
        };
        let old = run.best;
        run.check_with_points(&f, &points)?;
        if run.best > old {
            println!(
                "lift details t={t} level={k} extra={extra:?} guaranteed={}",
                points.len() + 1
            );
        }
    }
    Ok(())
}
