use super::{Goal, Metric, lifetime, plan::Task};
use crate::{
    exact::Q,
    math::{self, Result, require},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

pub struct Worker {
    pub task: Task,
    pub dir: PathBuf,
    pub budget: u64,
    pub start: u64,
    pub launched: Instant,
    child: Child,
    stdout: BufReader<File>,
    partial: Vec<u8>,
    pub counters: BTreeMap<String, u64>,
    pub found_orbit: bool,
    pub fixed_grid_exhausted: bool,
    pub reported_done: bool,
    pub candidates: usize,
    pub accepted: usize,
    pub verification_errors: usize,
}

impl Worker {
    pub fn spawn(
        binary: &Path,
        dir: PathBuf,
        task: Task,
        budget: u64,
        start: u64,
    ) -> io::Result<Self> {
        let mut command = Command::new(binary);
        command
            .args(&task.args)
            .args(["--budget", &budget.to_string()]);
        if start > 0 {
            command.args(["--start", &start.to_string()]);
        }
        let stdout = dir.join("stdout.log");
        let output = File::create(&stdout)?;
        let log = BufReader::new(File::open(&stdout)?);
        let child = lifetime::spawn(
            command
                .stdout(output)
                .stderr(File::create(dir.join("stderr.log"))?),
        )?;
        Ok(Self {
            task,
            dir,
            budget,
            start,
            launched: Instant::now(),
            child,
            stdout: log,
            partial: Vec::new(),
            counters: BTreeMap::new(),
            found_orbit: false,
            fixed_grid_exhausted: false,
            reported_done: false,
            candidates: 0,
            accepted: 0,
            verification_errors: 0,
        })
    }

    pub fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    pub fn stop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    pub fn measured_work(&self) -> Option<u64> {
        if self.reported_done {
            if let Some(visited) = self.counters.get("visited") {
                return Some(visited.saturating_sub(self.start).min(self.budget));
            }
            return self
                .counters
                .get("leaves")
                .copied()
                .map(|n| n.min(self.budget));
        }
        None
    }

    pub fn observed_work(&self) -> Option<u64> {
        self.measured_work().or_else(|| {
            self.counters
                .get("visited")
                .map(|n| n.saturating_sub(self.start))
                .or_else(|| self.counters.get("total_leaves").copied())
        })
    }

    pub fn work_unit(&self) -> &'static str {
        match self.task.method.as_str() {
            "cycle" | "odd-cycle" | "tail" => "meet_in_the_middle_leaves",
            "elementary-cycle" | "elementary-tail" => "formula_constructions",
            _ if self.task.argument("--interval") => "sparse_lattice_vectors",
            _ => "candidate_normalisations",
        }
    }

    pub fn drain(&mut self) -> io::Result<Vec<Value>> {
        let mut records = Vec::new();
        while self.stdout.read_until(b'\n', &mut self.partial)? != 0 {
            if self.partial.last() != Some(&b'\n') {
                break;
            }
            if self.partial.starts_with(b"{") {
                if let Ok(record) = serde_json::from_slice::<Value>(&self.partial) {
                    if let Some(work) = record.get("work").and_then(Value::as_object) {
                        for (key, value) in work {
                            if let Some(n) = value.as_u64() {
                                self.counters.insert(key.clone(), n);
                            }
                        }
                    }
                    records.push(record);
                }
            } else if self.partial.starts_with(b"done ") || self.partial.starts_with(b"orbit mode=")
            {
                let line = String::from_utf8_lossy(&self.partial);
                let done = line.starts_with("done ");
                self.reported_done |= done;
                for token in line.split_whitespace() {
                    if let Some((key, value)) = token.split_once('=') {
                        if key == "found" && done {
                            self.found_orbit = value == "true";
                        } else if key == "exhausted" && !done {
                            self.fixed_grid_exhausted = value == "true";
                        } else if let Ok(n) = value.parse() {
                            if matches!(
                                key,
                                "visited"
                                    | "exact_graphs"
                                    | "grid_skips"
                                    | "sample_skips"
                                    | "exceptional"
                                    | "grids"
                                    | "leaves"
                                    | "total_leaves"
                                    | "trials"
                                    | "elapsed_ms"
                            ) {
                                self.counters.insert(key.into(), n);
                            }
                        }
                    }
                }
            }
            self.partial.clear();
        }
        Ok(records)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Best {
    pub origin: Origin,
    pub reproduction_level: Option<u8>,
    pub value: usize,
    pub complete_count: bool,
    pub task: Task,
    pub job: String,
    pub certificate: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    CurrentExecution,
    InheritedReverified,
}

fn is_tail(record: &Value) -> bool {
    matches!(record["mode"].as_str(), Some("tail" | "elementary-tail"))
}
fn is_cycle(record: &Value) -> bool {
    matches!(
        record["mode"].as_str(),
        Some("cycle" | "odd-cycle" | "elementary-cycle")
    )
}

fn values(record: &Value, key: &str) -> Result<Vec<Q>> {
    record[key]
        .as_array()
        .ok_or_else(|| format!("missing {key}"))?
        .iter()
        .map(|x| x.as_str().ok_or_else(|| format!("invalid {key}"))?.parse())
        .collect()
}

pub fn estimate(goal: Goal, record: &Value) -> Option<(usize, bool)> {
    let number = |key: &str| usize::try_from(record[key].as_u64()?).ok();
    if number("degree")? != goal.degree {
        return None;
    }
    match goal.metric {
        Metric::Points => {
            if let Some(count) = number("count") {
                return Some((count, true));
            }
            if let Some(lower) = number("lower_bound") {
                return Some((lower, false));
            }
            let extra = if is_tail(record) || record["mode"] == "odd-cycle" {
                2
            } else {
                1
            };
            number("length")?.checked_add(extra).map(|n| (n, false))
        }
        Metric::Tail if is_tail(record) => Some((number("length")?, false)),
        Metric::Period if is_cycle(record) => Some((number("length")?, false)),
        _ => None,
    }
}

pub fn better(score: (usize, bool), previous: Option<&Best>) -> bool {
    previous.is_none_or(|best| score > (best.value, best.complete_count))
}

/// The search is permitted to find candidates heuristically. Check the certificate
/// by exact evaluation or a fresh graph enumeration before accepting its value.
pub fn verify(
    binary: &Path,
    goal: Goal,
    task: &Task,
    mut record: Value,
    dir: &Path,
    label: &str,
    deadline: Instant,
) -> Result<Best> {
    let (value, complete_count) = estimate(goal, &record).ok_or("inapplicable witness")?;
    require(
        record["mode"] == task.method,
        "witness mode differs from scheduled method",
    )?;
    require(
        record["level"] == task.level,
        "witness input level differs from the scheduled level",
    )?;
    let f = values(&record, "coefficients")?;
    require(
        math::degree(&f) == Some(goal.degree),
        "witness has the wrong degree",
    )?;
    if complete_count {
        verify_graph(binary, &record, value, dir, label, deadline)?;
    } else if record.get("orbit").is_some() {
        let orbit = values(&record, "orbit")?;
        let tail = is_tail(&record);
        require(
            orbit.len() >= 2 && math::distinct(&orbit),
            "orbit repeats or is too short",
        )?;
        let terminal = if tail {
            orbit.last().unwrap()
        } else {
            &orbit[0]
        };
        require(
            orbit
                .windows(2)
                .all(|edge| math::eval(&f, &edge[0]) == edge[1])
                && math::eval(&f, orbit.last().unwrap()) == *terminal,
            "orbit arrow failed",
        )?;
        let true_value = if goal.metric == Metric::Points {
            let odd = record["mode"] == "odd-cycle";
            if odd {
                require(
                    f.iter().step_by(2).all(Q::is_zero) && orbit.iter().all(|x| !x.is_zero()),
                    "zero is not an additional fixed point off the odd cycle",
                )?;
                record["additional_fixed_points"] = serde_json::json!(["0"]);
            }
            orbit.len() + 1 + usize::from(odd)
        } else {
            orbit.len() - usize::from(tail)
        };
        require(true_value == value, "incorrect orbit length or point bound")?;
    } else if record.get("invariant_points").is_some() {
        let points = values(&record, "invariant_points")?;
        require(
            goal.metric == Metric::Points
                && points.len() + 1 == value
                && math::invariant_set(&f, &points),
            "claimed finite set is not forward invariant or has the wrong cardinality",
        )?;
    } else {
        let images = values(&record, "interval_images")?;
        require(
            goal.metric == Metric::Points && !images.is_empty() && value == images.len() + 1,
            "incorrect interval lower bound",
        )?;
        require(
            images.iter().enumerate().all(|(x, y)| {
                y.d.to_i64() == Some(1)
                    && y.n
                        .to_i64()
                        .is_some_and(|i| i >= 0 && (i as usize) < images.len())
                    && math::eval(&f, &Q::from(x as i64)) == *y
            }),
            "interval is not invariant",
        )?;
    }
    Ok(Best {
        origin: Origin::CurrentExecution,
        reproduction_level: Some(task.level),
        value,
        complete_count,
        task: task.clone(),
        job: label.into(),
        certificate: record,
    })
}

fn verify_graph(
    binary: &Path,
    record: &Value,
    value: usize,
    dir: &Path,
    label: &str,
    deadline: Instant,
) -> Result<()> {
    let radius = record["radius"].as_i64().ok_or("missing radius")?;
    let grid = record["grid_size"].as_u64().ok_or("missing grid size")?;
    let mut points = values(record, "finite_points")?;
    let polynomial = values(record, "coefficients")?;
    require(
        math::distinct(&points) && points.len() + 1 == value,
        "incorrect point count",
    )?;
    require(Instant::now() < deadline, "verification budget expired")?;
    let path = dir.join(format!("{label}.verify.log"));
    let out = File::create(&path).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(binary);
    command
        .args([
            "verify",
            "--coeff",
            &crate::data::seq(&polynomial),
            "--grid",
            &grid.to_string(),
            "--radius",
            &radius.to_string(),
            "--growth",
            "3/2",
        ])
        .stdout(out)
        .stderr(err);
    let mut child = lifetime::spawn(&mut command).map_err(|e| e.to_string())?;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            other => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match other {
                    Err(e) => e.to_string(),
                    _ => "verification budget expired".into(),
                });
            }
        }
    };
    require(
        status.success(),
        format!("exact enumeration failed, see {}", path.display()),
    )?;
    let transcript = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut actual = None;
    let mut statistics = [None; 3];
    for field in transcript.split_whitespace() {
        if let Some(xs) = field.strip_prefix("points=") {
            actual = Some(if xs.is_empty() {
                vec![]
            } else {
                math::rationals(xs)?
            });
        }
        if let Some((name, n)) = field.split_once('=') {
            if let Some(i) = ["count", "period", "tail"]
                .iter()
                .position(|&key| key == name)
            {
                statistics[i] = n.parse::<u64>().ok();
            }
        }
    }
    points.sort();
    require(
        statistics[0] == Some(value as u64)
            && actual == Some(points)
            && statistics[1..] == [record["period"].as_u64(), record["tail"].as_u64()],
        "exact graph differs from emitted witness",
    )
}
