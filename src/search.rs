use crate::{Result, arithmetic::Q, certificate::Certificate, construct, require};
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cycle,
    Tail,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub workers: usize,
    pub memory_mb: usize,
    pub degree: usize,
    pub length: Option<usize>,
    pub seconds: u64,
    pub budget: u64,
    pub seed: u64,
    pub bound: i64,
    pub support: Option<Vec<Q>>,
    pub width: Option<usize>,
    pub strategy: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub domain: serde_json::Value,
    pub objective: String,
    pub degree: usize,
    pub target_length: usize,
    pub strategy: String,
    pub seed: u64,
    pub coordinate_bound: i64,
    pub candidates_examined: u64,
    pub elapsed_ms: u128,
    pub status: String,
    pub finite_domain_complete: bool,
    pub witness: Option<Certificate>,
}

pub fn run(
    kind: Kind,
    opts: &Options,
    progress: impl FnMut(u64, Duration, &str) + Send,
) -> Result<Report> {
    run_collect(kind, opts, None, progress)
}
pub fn run_collect(
    kind: Kind,
    opts: &Options,
    collector: Option<crate::collection::Shared>,
    progress: impl FnMut(u64, Duration, &str) + Send,
) -> Result<Report> {
    require(
        (1..=4).contains(&opts.workers) && (16..=4096).contains(&opts.memory_mb),
        "workers must be 1..4 and search memory 16..4096 MiB",
    )?;
    require(
        (2..=128).contains(&opts.degree),
        "search degree must be at least 2",
    )?;
    require(opts.seconds > 0, "--seconds must be positive")?;
    require(opts.budget > 0, "--budget must be positive")?;
    require(opts.bound >= 1, "--bound must be positive")?;
    let baseline = if kind == Kind::Cycle {
        opts.degree + 1
    } else {
        opts.degree
    };
    let target = opts.length.unwrap_or_else(|| {
        if kind == Kind::Cycle && opts.degree % 2 == 1 {
            opts.degree + 3
        } else {
            baseline + 1
        }
    });
    require(target >= 2, "target orbit length is too short")?;
    let strategy = choose_strategy(kind, opts.degree, target, &opts.strategy)?;
    let start = Instant::now();

    if collector.is_none()
        && target == baseline
        && opts.support.is_none()
        && opts.strategy == "auto"
    {
        let c = construct::elementary(opts.degree, kind == Kind::Tail)?;
        let cert = construct::certificate(&c);
        return Ok(Report {
            domain: serde_json::json!({"construction":"binomial"}),
            objective: objective(kind).into(),
            degree: opts.degree,
            target_length: target,
            strategy: "elementary_binomial".into(),
            seed: opts.seed,
            coordinate_bound: opts.bound,
            candidates_examined: 1,
            elapsed_ms: start.elapsed().as_millis(),
            status: "witness_found".into(),
            finite_domain_complete: false,
            witness: Some(cert),
        });
    }

    moment_search(kind, opts, target, &strategy, collector, progress)
}

fn choose_strategy(kind: Kind, degree: usize, length: usize, requested: &str) -> Result<String> {
    let automatic = requested == "auto";
    let result = if automatic && kind == Kind::Cycle && degree % 2 == 1 && length % 2 == 0 {
        "odd"
    } else if automatic {
        "general"
    } else {
        requested
    };
    require(
        matches!(result, "general" | "odd"),
        "--strategy must be auto, general, or odd",
    )?;
    require(
        result != "odd" || (kind == Kind::Cycle && degree % 2 == 1 && length % 2 == 0),
        "odd strategy requires an odd degree and an even cycle length",
    )?;
    Ok(result.into())
}

fn objective(kind: Kind) -> &'static str {
    if kind == Kind::Cycle { "cycle" } else { "tail" }
}

fn moment_search(
    kind: Kind,
    opts: &Options,
    target: usize,
    strategy: &str,
    collector: Option<crate::collection::Shared>,
    mut progress: impl FnMut(u64, Duration, &str) + Send,
) -> Result<Report> {
    use crate::moment as m;
    let start = Instant::now();
    let tail = kind == Kind::Tail;
    let odd = strategy == "odd";
    let n = if odd { target / 2 } else { target }
        .checked_add(usize::from(tail))
        .ok_or("length overflow")?;
    require(
        if odd {
            n <= 31 && n > opts.degree / 2
        } else {
            n <= 24 && n > opts.degree
        },
        "general search needs degree < support size <= 24",
    )?;
    let width = opts.width.unwrap_or(n.min(if odd { 12 } else { 10 }));
    require(
        (2..=14).contains(&width),
        "assignment width must be 2 through 14",
    )?;
    // Allow for vector growth and hash-table reallocation, including the widest
    // fingerprint key. Fixed-size setup and worker stacks have a separate reserve.
    let workers = if odd { opts.workers } else { 1 };
    let usable = opts.memory_mb.saturating_sub(8 + 4 * workers) * 1024 * 1024 / workers;
    require(
        usable >= 1024 * 1024,
        "memory budget too small for requested workers",
    )?;
    let key_bytes = if n.saturating_sub(if odd { opts.degree / 2 } else { opts.degree } + 1) > 4 {
        1024
    } else {
        256
    };
    let max_entries = usable / key_bytes;
    let k = width.min(n) / 2;
    let table_bound = (1..=k).product::<usize>() * if odd { 1 << k } else { 1 };
    require(
        odd || table_bound.min(opts.budget as usize) <= max_entries,
        "memory budget too small for assignment table; reduce width or increase --memory-mb",
    )?;
    let mut examined = 0;
    let mut grids = 0;
    let mut witness = None;
    let mut complete = true;
    let mut indices: Vec<i64> = (0..n as i64).collect();
    let mut status = "finite_domain_exhausted";
    let mut last = Instant::now();
    loop {
        if start.elapsed().as_secs() >= opts.seconds {
            status = "time_limit";
            complete = false;
            break;
        }
        if examined >= opts.budget {
            status = "candidate_budget";
            complete = false;
            break;
        }
        let support = if let Some(x) = &opts.support {
            require(x.len() == n, "support size differs from target")?;
            x.clone()
        } else {
            if indices[n - 1] > opts.bound - i64::from(odd) {
                break;
            }
            indices
                .iter()
                .map(|&i| Q::from(i + i64::from(odd)))
                .collect()
        };
        let config = m::Options {
            collector: collector.clone(),
            degree: opts.degree,
            budget: opts.budget - examined,
            width,
            trials: 16,
            seed: opts.seed.wrapping_add(grids),
            skip_trials: 0,
        };
        let mut tick = |_, l| {
            if last.elapsed().as_secs() >= 1 {
                progress(examined + l, start.elapsed(), strategy);
                last = Instant::now()
            }
            start.elapsed().as_secs() >= opts.seconds
        };
        let result = if odd {
            m::signed(
                support.clone(),
                &config,
                workers,
                if table_bound <= max_entries {
                    3_000_000
                } else {
                    max_entries as u64
                },
                &mut tick,
            )
        } else {
            m::search(
                support.clone(),
                if tail { m::Kind::Tail } else { m::Kind::Cycle },
                &config,
                &mut tick,
            )
        }?;
        examined += result.leaves;
        grids += 1;
        if let Some(points) = result.certificate {
            let f = m::ordered(opts.degree, &points, tail)?;
            let cert = Certificate::SearchWitness {
                polynomial: f.coefficients().to_vec(),
                degree: opts.degree,
                points,
                tail,
                strategy: strategy.into(),
                parameters: serde_json::json!({"support":support,"width":width,"seed":config.seed,"trials":result.trials}),
                complete_graph: false,
            };
            cert.verify()?;
            witness = Some(cert);
            status = "witness_found";
            complete = false;
            break;
        }
        complete &= result.exhausted;
        if opts.support.is_some() {
            break;
        }
        // Colexicographic order visits compact supports first.
        let i = (0..n)
            .find(|&i| i + 1 == n || indices[i] + 1 < indices[i + 1])
            .unwrap();
        indices[i] += 1;
        for (j, x) in indices[..i].iter_mut().enumerate() {
            *x = j as i64
        }
    }
    if !complete && witness.is_none() {
        status = if start.elapsed().as_secs() >= opts.seconds {
            "time_limit"
        } else if examined >= opts.budget {
            "candidate_budget"
        } else {
            "heuristic_domain_finished"
        }
    }
    Ok(Report {
        domain: serde_json::json!({"fixed_support":opts.support,"support_size":n,"integer_min":i64::from(odd),"integer_max":opts.bound,"width":width,"workers":workers,"memory_mb":opts.memory_mb,"seconds":opts.seconds,"leaf_budget":opts.budget,"supports_examined":grids,"odd_symmetry":odd,"fixed_endpoint":tail}),
        objective: objective(kind).into(),
        degree: opts.degree,
        target_length: target,
        strategy: strategy.into(),
        seed: opts.seed,
        coordinate_bound: opts.bound,
        candidates_examined: examined,
        elapsed_ms: start.elapsed().as_millis(),
        status: status.into(),
        finite_domain_complete: complete,
        witness,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::polynomial::Polynomial;
    #[test]
    fn answer_free_discovery_is_reproducible() {
        let o = Options {
            workers: 1,
            memory_mb: 256,
            degree: 3,
            length: Some(4),
            seconds: 1,
            budget: 100,
            seed: 7,
            bound: 3,
            support: None,
            width: None,
            strategy: "odd".into(),
        };
        let a = run(Kind::Cycle, &o, |_, _, _| {}).unwrap();
        let b = run(Kind::Cycle, &o, |_, _, _| {}).unwrap();
        assert_eq!(a.status, "witness_found");
        assert_eq!(a.strategy, "odd");
        assert_eq!(
            serde_json::to_string(&a.witness).unwrap(),
            serde_json::to_string(&b.witness).unwrap()
        );
    }
    #[test]
    fn bounded_failure_is_honest() {
        let o = Options {
            workers: 1,
            memory_mb: 256,
            degree: 8,
            length: Some(20),
            seconds: 1,
            budget: 1,
            seed: 1,
            bound: 2,
            support: None,
            width: None,
            strategy: "general".into(),
        };
        let r = run(Kind::Cycle, &o, |_, _, _| {}).unwrap();
        assert_eq!(r.status, "finite_domain_exhausted");
        assert!(r.finite_domain_complete);
    }

    #[test]
    fn later_degree_41_odd_witness_verifies_in_new_core() {
        // Post-publication period-44 witness. Reconstructing the polynomial
        // from the orbit avoids trusting its stored coefficient list.
        let text = "2,-9,15,-7,-3,23,6,-20,10,-19,18,-16,-11,-4,-5,22,13,-17,21,8,-14,12,-2,9,-15,7,3,-23,-6,20,-10,19,-18,16,11,4,5,-22,-13,17,-21,-8,14,-12";
        let points: Vec<Q> = text.split(',').map(|x| x.parse().unwrap()).collect();
        let outputs: Vec<_> = points
            .iter()
            .cycle()
            .skip(1)
            .take(points.len())
            .cloned()
            .collect();
        let f = Polynomial::interpolate(&points, &outputs).unwrap();
        assert_eq!(f.degree(), 41);
        assert!(points.iter().zip(outputs).all(|(x, y)| f.eval(x) == y));
        assert!(
            f.coefficients()
                .iter()
                .enumerate()
                .all(|(i, c)| i % 2 == 1 || c.is_zero())
        );
    }
}
