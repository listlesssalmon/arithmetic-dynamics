use super::{Goal, Metric, Strategy};
use crate::{data, math::Result, search};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ROUNDS: usize = 5;
const GRID_CAP: &str = "400000";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub method: String,
    pub level: u8,
    pub quota: u64,
    pub args: Vec<String>,
    pub supplied: Value,
    pub discovers: String,
}

impl Task {
    fn new(goal: Goal, id: impl Into<String>, method: &str, level: u8, quota: u64) -> Self {
        Self {
            id: id.into(),
            method: method.into(),
            level,
            quota,
            args: vec![method.into(), "--degree".into(), goal.degree.to_string()],
            supplied: Value::Null,
            discovers: String::new(),
        }
    }

    fn arg(mut self, name: &str, value: impl ToString) -> Self {
        self.args.extend([format!("--{name}"), value.to_string()]);
        self
    }

    fn inputs(mut self, value: Value, discovers: &str) -> Self {
        self.supplied = value;
        self.discovers = discovers.into();
        self
    }

    pub fn argument(&self, name: &str) -> bool {
        self.args
            .get(1..)
            .is_some_and(|args| args.chunks_exact(2).any(|pair| pair[0] == name))
    }

    pub fn resumable(&self) -> bool {
        self.level == 2
            && matches!(
                self.method.as_str(),
                "pte" | "lift" | "multiple" | "partial"
            )
    }

    fn fibre(self, minimum: usize) -> Self {
        self.arg("grid", GRID_CAP).arg("minimum", minimum)
    }
}

fn pairs(goal: Goal, lift: bool, id: &str, quota: u64) -> Result<Option<Task>> {
    let size = goal.degree - usize::from(lift);
    let sets: Vec<_> = search::pairs(size, None, true)?
        .into_iter()
        .map(|(a, b)| [data::seq(&a), data::seq(&b)])
        .collect();
    if sets.is_empty() {
        return Ok(None);
    }
    let (method, discovers) = if lift {
        ("lift", "lift parameters and exact preperiodic sets")
    } else {
        ("pte", "affine normalisations and exact preperiodic sets")
    };
    Ok(Some(Task::new(goal, id, method, 2, quota).fibre(0).inputs(
        json!({"source":"PTE corpus", "pairs":sets}),
        discovers,
    )))
}

fn reproduction(goal: Goal) -> Result<Vec<Task>> {
    let d = goal.degree;
    let mut tasks = Vec::new();
    if goal.metric != Metric::Points {
        let tail = goal.metric == Metric::Tail;
        if let Ok(nodes) = data::unordered(d, tail) {
            let signed = !tail
                && d % 2 == 1
                && nodes.len() % 2 == 0
                && nodes.iter().zip(nodes.iter().rev()).all(|(a, b)| *a == -b);
            let method = if tail {
                "tail"
            } else if signed {
                "odd-cycle"
            } else {
                "cycle"
            };
            let width = if tail || signed {
                24
            } else if nodes.len() > 13 {
                12
            } else {
                nodes.len()
            };
            let selected: Vec<_> = nodes
                .into_iter()
                .filter(|x| !signed || x.n.sign() > 0)
                .collect();
            let selected = data::seq(&selected);
            let quota = if tail && [12, 13].contains(&d) {
                280_000_000
            } else {
                35_000_000
            };
            tasks.push(
                Task::new(goal, "manuscript-orbit", method, 3, quota)
                    .arg("points", &selected)
                    .arg("width", width)
                    .arg("trials", 1000)
                    .inputs(
                        json!({"source":"manuscript unordered nodes", "nodes": selected,
                    "positive_representatives": signed}),
                        "orbit order and polynomial coefficients",
                    ),
            );
        }
        return Ok(tasks);
    }

    match d {
        2 | 4 | 6 => {
            let (norms, fibres, bound) = match d {
                2 => ("1,3,5,7", 4, 7),
                4 => ("2210", 3, 50),
                _ => ("5187", 3, 83),
            };
            tasks.push(
                Task::new(goal, "manuscript-norm", "multiple", 2, 10_000)
                    .arg("norms", norms)
                    .arg("fibres", fibres)
                    .arg("bound", bound)
                    .fibre(0)
                    .inputs(
                        json!({"source":"manuscript radii or norms", "values":norms}),
                        "compatible fibres, normalisations and exact preperiodic sets",
                    ),
            );
        }
        3 => {
            let (a, b) = ("0,7,8", "2,3,10");
            tasks.push(
                Task::new(goal, "manuscript-cubic", "pte", 2, 1_000)
                    .arg("a", a)
                    .arg("b", b)
                    .fibre(0)
                    .inputs(
                        json!({"source":"manuscript cubic split fibres", "pair":[a,b]}),
                        "affine normalisations and exact preperiodic sets",
                    ),
            );
        }
        7 | 14 | 15 => {
            let bound = match d {
                7 => 33,
                14 => 20,
                _ => 19,
            };
            let roots = data::seq(&search::manuscript_partial(d)?);
            tasks.push(
                Task::new(goal, "manuscript-partial", "partial", 2, 20_000)
                    .arg("roots", &roots)
                    .arg("bound", bound)
                    .fibre(goal.target.min(d + 5))
                    .inputs(
                        json!({"source":"manuscript split root core", "roots":roots}),
                        "sampled fibres, normalisations and exact preperiodic sets",
                    ),
            );
        }
        11 | 13 => {
            if let Some(task) = pairs(goal, true, "manuscript-lift", 50_000)? {
                tasks.push(task.arg("bound", if d == 11 { 450 } else { 50 }));
            }
        }
        _ => {}
    }
    if let Some(task) = pairs(goal, false, "corpus-pte", 10_000)? {
        tasks.push(task);
    }
    if d >= 3 && ![11, 13].contains(&d) {
        if let Some(task) = pairs(goal, true, "corpus-lift", 20_000)? {
            tasks.push(task.arg("bound", 32));
        }
    }
    Ok(tasks)
}

fn generated_orbits(goal: Goal, round: usize, keep_going: bool) -> Vec<Task> {
    let d = goal.degree;
    let metric = if goal.metric == Metric::Points && round % 2 == 1 {
        Metric::Tail
    } else if goal.metric == Metric::Points {
        Metric::Period
    } else {
        goal.metric
    };
    let round = if goal.metric == Metric::Points {
        round / 2
    } else {
        round
    };
    // Both parity branches are useful for a points target. For orbit targets the
    // signed engine can certify the next even length if the requested length is odd.
    let tail = metric == Metric::Tail;
    let floor = (d + 1 - usize::from(tail)).max(2);
    let target = if goal.metric == Metric::Points {
        goal.target.saturating_sub(if tail { 2 } else { 1 })
    } else {
        goal.target
    };
    let mut tasks = Vec::new();
    for (method, maximum, signed) in if tail {
        vec![("tail", 23, false)]
    } else if d % 2 == 1 {
        vec![("odd-cycle", 48, true), ("cycle", 24, false)]
    } else {
        vec![("cycle", 24, false)]
    } {
        if floor > maximum {
            continue;
        }
        // The odd cycle leaves zero fixed outside the cycle.
        let desired = target.saturating_sub(usize::from(goal.metric == Metric::Points && signed));
        let base = desired.clamp(floor, maximum);
        let mut lengths = vec![base];
        if floor < base && round >= 1 {
            lengths.push(floor);
        }
        if keep_going && base < maximum {
            lengths.insert(0, base + 1);
        }
        let mut seen = BTreeSet::new();
        for (i, requested) in lengths.into_iter().enumerate() {
            let n = if signed {
                requested.next_multiple_of(2)
            } else {
                requested
            };
            if n > maximum || !seen.insert(n) {
                continue;
            }
            let nodes = if signed { n / 2 } else { n + usize::from(tail) };
            // Each family advances through disjoint diameter / largest-magnitude bands.
            // A newly introduced shorter length starts at the smallest band.
            let band = if i > 0 && !keep_going && n != base {
                round - 1
            } else {
                round
            };
            let centre = if signed { nodes + 3 } else { nodes + 1 };
            let span = centre + 2 * band;
            let min = if band == 0 { 0 } else { span - 1 };
            let quota = if signed && nodes >= 15 {
                1_500_000
            } else if signed {
                10_000_000 * (round as u64 + 1)
            } else {
                6_000_000 * (round as u64 + 1)
            };
            tasks.push(
                Task::new(goal, format!("{method}-{n}-span-{span}"), method, 4, quota)
                    .arg("length", n)
                    .arg("span", span)
                    .arg("min-span", min)
                    .arg("sets-limit", 75 + 45 * round)
                    .arg("width", if signed { 24 } else { nodes.min(12) })
                    .arg("trials", 80 + round * 30)
                    .inputs(
                        json!({"source":"generated integer grids", "min_span":min, "max_span":span,
                    "orbit_length":n, "positive_representatives":signed}),
                        "unordered nodes, orbit order and polynomial coefficients",
                    ),
            );
            // Also try bounded nonintegral coordinates once for the main length.
            if round == 2 && i == 0 {
                tasks.push(
                    Task::new(goal, format!("{method}-{n}-rational"), method, 4, quota / 2)
                        .arg("length", n)
                        .arg("span", centre)
                        .arg("denominator", 2)
                        .arg("sets-limit", 85)
                        .arg("width", if signed { 24 } else { nodes.min(11) })
                        .arg("trials", 50)
                        .inputs(
                            json!({"source":"generated rational grids", "numerator_bound":centre,
                        "denominator_bound":2, "orbit_length":n}),
                            "unordered nodes, orbit order and polynomial coefficients",
                        ),
                );
            }
        }
    }
    tasks
}

fn exploratory(goal: Goal, round: usize, keep_going: bool) -> Result<Vec<Task>> {
    let mut orbit_jobs = generated_orbits(goal, round, keep_going);
    if goal.metric != Metric::Points {
        return Ok(orbit_jobs);
    }
    let d = goal.degree;
    let mut tasks = Vec::new();
    if round == 0 {
        if let Some(task) = pairs(goal, false, "corpus-pte", 10_000)? {
            tasks.push(task);
        }
    }
    if d >= 3 {
        if let Some(task) = pairs(
            goal,
            true,
            &format!("lift-window-{round}"),
            20_000 * (round + 1) as u64,
        )? {
            let lower = match d {
                11 => 450,
                13 => 50,
                _ => 32,
            } as i64
                + 24 * round as i64;
            let upper = lower + 24;
            let window: Vec<_> = search::bounded_points(upper, 2)
                .into_iter()
                .filter(|x| {
                    // Distinct integer windows and, once, rational values from inside the first one.
                    let outside = x < &(-lower).into() || x > &lower.into();
                    outside || (round == 0 && x.d.to_i64() != Some(1))
                })
                .collect();
            tasks.push(task.arg("u", data::seq(&window)));
        }
    }
    let bound = d + 5 + round * 3;
    let quota = 4_000 + 5_000 * round as u64;
    if d <= 32 {
        tasks.push(
            Task::new(goal, format!("generated-pte-{bound}"), "pte", 4, quota)
                .arg("generate", 1)
                .arg("bound", bound)
                .fibre(0)
                .inputs(
                    json!({"source":"generated integer root subsets", "height":bound}),
                    "ideal pairs, affine normalisations and exact preperiodic sets",
                ),
        );
    }
    if [2, 4, 6].contains(&d) || d <= 16 && round >= 2 {
        let h = if d <= 6 { 28 + 20 * round } else { bound };
        let fibres = if d == 2 && round % 2 == 0 {
            4
        } else if round % 2 == 1 {
            2
        } else {
            3
        };
        tasks.push(
            Task::new(
                goal,
                format!("generated-multiple-{h}"),
                "multiple",
                4,
                3 * quota,
            )
            .arg("bound", h)
            .arg("fibres", fibres)
            .fibre(0)
            .inputs(
                json!({"source":"generated norm or moment classes", "height":h, "fibres":fibres}),
                "compatible fibres, normalisations and exact preperiodic sets",
            ),
        );
    }
    if d <= 28 {
        tasks.push(
            Task::new(
                goal,
                format!("generated-partial-{bound}"),
                "partial",
                4,
                quota,
            )
            .arg("bound", bound)
            .arg("core-limit", 4 + 2 * round)
            .arg("denominator", if round >= 3 { 2 } else { 1 })
            .fibre(goal.target.min(d + 3))
            .inputs(
                json!({"source":"generated symmetric root cores", "height":bound}),
                "root cores, sampled fibres, normalisations and exact preperiodic sets",
            ),
        );
    }
    if d <= 24 {
        let nodes = d + 1 + round.min(4);
        tasks.push(
            Task::new(goal, format!("interval-{nodes}"), "partial", 4, 3 * quota)
                .arg("interval", nodes)
                .arg("support", 3 + usize::from(round >= 2))
                .fibre(0)
                .inputs(
                    json!({"source":"consecutive integer interval", "nodes":nodes}),
                    "a degree-constrained polynomial preserving the interval",
                ),
        );
    }
    if round == 0 && goal.target <= d + 7 && !orbit_jobs.is_empty() {
        tasks.insert(0, orbit_jobs.remove(0));
    }
    tasks.extend(orbit_jobs);
    Ok(tasks)
}

pub fn schedule(goal: Goal, strategy: Strategy, keep_going: bool) -> Result<Vec<Vec<Task>>> {
    let mut waves = Vec::new();
    let mut ids = BTreeSet::new();
    if strategy != Strategy::Explore {
        let mut jobs = reproduction(goal)?;
        jobs.retain(|job| ids.insert(job.id.clone()));
        if !jobs.is_empty() {
            waves.push(jobs);
        }
    }
    if strategy != Strategy::Reproduce {
        let elementary = match goal.metric {
            Metric::Period if goal.target <= goal.degree + 1 => Some("elementary-cycle"),
            Metric::Tail if goal.target <= goal.degree => Some("elementary-tail"),
            _ => None,
        };
        if let Some(method) = elementary {
            waves.push(vec![Task::new(goal, method, method, 4, 1).inputs(
                json!({"source": "elementary binomial interpolation", "domain": "0 through degree"}),
                "polynomial coefficients and exact orbit",
            )]);
        }
        for round in 0..ROUNDS {
            let mut jobs = exploratory(goal, round, keep_going)?;
            jobs.retain(|job| ids.insert(job.id.clone()));
            if !jobs.is_empty() {
                waves.push(jobs);
            }
        }
    }
    Ok(waves)
}
