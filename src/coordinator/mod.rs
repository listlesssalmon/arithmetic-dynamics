mod checkpoint;
pub(crate) mod lifetime;
mod plan;
mod worker;

use crate::{
    Args,
    math::{Result, require},
};
use plan::Task;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use worker::{Best, Origin, Worker};

const HELP: &str = "arithmetic-dynamics search --degree D (--points N | --period N | --tail N)
  --strategy auto|reproduce|explore   Default auto
  --budget N                         Sum of engine work quotas
  --seconds S                        Wall-clock limit, default 120
  --jobs N                           Maximum parallel workers, default 2
  --invariant-fallback               Allow certified point lower bounds when a fibre grid is too large
  --continue                         Seek improvements after reaching the target
  --output DIR                       Parent for unique run directories, default search-runs
  --resume RUN-DIR                   Continue from a checkpoint in a new, linked run
  Targets are lower bounds. Points include infinity. Tail means a tail to a fixed point.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    Points,
    Period,
    Tail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    degree: usize,
    metric: Metric,
    target: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    Auto,
    Reproduce,
    Explore,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Config {
    goal: Goal,
    strategy: Strategy,
    keep_going: bool,
    invariant_fallback: bool,
    budget: u64,
    seconds: f64,
    jobs: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct State {
    completed: BTreeSet<String>,
    non_exhaustive: BTreeSet<String>,
    cursors: BTreeMap<String, u64>,
    best: Option<Best>,
}

fn io<T>(value: io::Result<T>) -> Result<T> {
    value.map_err(|e| e.to_string())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&io(fs::read(path))?).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut contents = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    contents.push(b'\n');
    let temp = path.with_extension("tmp");
    io(fs::write(&temp, contents))?;
    io(fs::rename(&temp, path))
}

fn new_directory(parent: &Path, goal: Goal) -> Result<PathBuf> {
    io(fs::create_dir_all(parent))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let prefix = format!(
        "d{}-{}-{}-{now}-{}",
        goal.degree,
        goal.metric.name(),
        goal.target,
        std::process::id()
    );
    for offset in 0.. {
        let candidate = parent.join(format!("{prefix}-{offset}"));
        match fs::create_dir(&candidate) {
            Ok(()) => return io(candidate.canonicalize()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    unreachable!()
}

impl Metric {
    fn name(self) -> &'static str {
        match self {
            Self::Points => "points",
            Self::Period => "period",
            Self::Tail => "tail",
        }
    }
}

fn options(raw: Vec<String>) -> Result<(Config, Option<PathBuf>, PathBuf, State)> {
    let mut raw = raw.into_iter();
    let mut flags = Vec::new();
    while let Some(key) = raw.next() {
        let boolean = matches!(key.as_str(), "--continue" | "--invariant-fallback");
        flags.push(key);
        if boolean {
            flags.push("1".into());
        } else {
            flags.push(raw.next().ok_or("missing option value")?);
        }
    }
    let args = Args::parse(flags.into_iter())?;
    args.accepts(&[
        "degree",
        "points",
        "period",
        "tail",
        "strategy",
        "budget",
        "seconds",
        "jobs",
        "continue",
        "output",
        "resume",
        "invariant-fallback",
    ])?;
    let from = args
        .get("resume")
        .map(PathBuf::from)
        .map(|p| io(p.canonicalize()))
        .transpose()?;
    let (mut config, mut state) = if let Some(path) = &from {
        require(
            ["degree", "points", "period", "tail", "strategy"]
                .iter()
                .all(|k| args.get(k).is_none()),
            "a resumed search retains its goal and strategy",
        )?;
        require(
            args.get("invariant-fallback").is_none(),
            "a resumed search retains its certificate policy",
        )?;
        checkpoint::load(path)?
    } else {
        let mut targets = [Metric::Points, Metric::Period, Metric::Tail]
            .into_iter()
            .filter_map(|m| args.get(m.name()).map(|target| (m, target)));
        let (metric, target) = targets
            .next()
            .ok_or("specify exactly one of --points, --period, or --tail")?;
        require(
            targets.next().is_none(),
            "specify exactly one target metric",
        )?;
        let goal = Goal {
            degree: args.value("degree", 0)?,
            metric,
            target: crate::data::number(target)?,
        };
        let strategy = match args.get("strategy").unwrap_or("auto") {
            "auto" => Strategy::Auto,
            "reproduce" => Strategy::Reproduce,
            "explore" => Strategy::Explore,
            _ => return Err("strategy must be auto, reproduce, or explore".into()),
        };
        let budget = if goal.metric == Metric::Points {
            50_000_000
        } else {
            400_000_000
        };
        (
            Config {
                goal,
                strategy,
                keep_going: false,
                invariant_fallback: args.get("invariant-fallback").is_some(),
                budget,
                seconds: 120.0,
                jobs: 2,
            },
            State::default(),
        )
    };
    config.budget = args.value("budget", config.budget)?;
    config.seconds = args.value("seconds", config.seconds)?;
    config.jobs = args.value("jobs", config.jobs)?;
    validate_config(&config)?;
    if args.get("continue").is_some() && !config.keep_going {
        let previous = waves(&config)?;
        config.keep_going = true;
        let next = waves(&config)?;
        let unchanged = |id: &str| {
            previous
                .iter()
                .flatten()
                .find(|t| t.id == id)
                .is_some_and(|old| next.iter().flatten().any(|new| old == new))
        };
        state.completed.retain(|id| unchanged(id));
        state.non_exhaustive.retain(|id| unchanged(id));
        state.cursors.retain(|id, _| unchanged(id));
    }
    let parent = args
        .get("output")
        .map(PathBuf::from)
        .or_else(|| {
            from.as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| PathBuf::from("search-runs"));
    Ok((config, from, parent, state))
}

fn validate_config(config: &Config) -> Result<()> {
    require(
        (2..=128).contains(&config.goal.degree) && config.goal.target > 0,
        "degree must be 2–128 and target must be positive",
    )?;
    require(
        !config.invariant_fallback || config.goal.metric == Metric::Points,
        "--invariant-fallback requires a point-count goal",
    )?;
    require(
        (1..=1_000_000_000).contains(&config.budget)
            && (0.001..=86_400.0).contains(&config.seconds)
            && (1..=32).contains(&config.jobs),
        "budget must be 1–1000000000, seconds 0.001–86400, jobs 1–32",
    )
}

fn waves(config: &Config) -> Result<Vec<Vec<Task>>> {
    let mut waves = plan::schedule(config.goal, config.strategy, config.keep_going)?;
    if config.invariant_fallback {
        for task in waves.iter_mut().flatten().filter(|task| {
            matches!(
                task.method.as_str(),
                "pte" | "multiple" | "partial" | "lift"
            ) && !task.argument("--interval")
        }) {
            task.args
                .extend(["--invariant-fallback".into(), "1".into()]);
        }
    }
    Ok(waves)
}

struct Session {
    config: Config,
    state: State,
    directory: PathBuf,
    binary: PathBuf,
    start: Instant,
    deadline: Instant,
    reserved: u64,
    charged: u64,
    allocated: u64,
    errors: usize,
    job_number: usize,
    verification_number: usize,
    active: Vec<Worker>,
}

impl Session {
    fn reached(&self) -> bool {
        self.state
            .best
            .as_ref()
            .is_some_and(|b| b.value >= self.config.goal.target)
    }

    fn save(&self) -> Result<()> {
        checkpoint::save(&self.directory, &self.config, &self.state)
    }

    fn available(&self) -> u64 {
        self.config.budget - self.charged - self.reserved
    }

    fn remaining_quota(&self, task: &Task) -> u64 {
        task.quota - self.state.cursors.get(&task.id).copied().unwrap_or(0)
    }

    fn launch(&mut self, task: Task, budget: u64) -> Result<()> {
        let cursor = self.state.cursors.get(&task.id).copied().unwrap_or(0);
        require(
            budget > 0 && budget <= self.remaining_quota(&task) && budget <= self.available(),
            "internal error: invalid task budget",
        )?;
        self.job_number += 1;
        let dir = self.directory.join(format!("job-{:04}", self.job_number));
        io(fs::create_dir(&dir))?;
        let mut arguments = task.args.clone();
        arguments.extend(["--budget".into(), budget.to_string()]);
        if cursor > 0 {
            arguments.extend(["--start".into(), cursor.to_string()]);
        }
        write_json(
            &dir.join("job.json"),
            &json!({
                "task":task, "arguments":arguments, "allocated_budget":budget, "start":cursor
            }),
        )?;
        println!(
            "starting {} method={} level={} budget={} supplied={} discovers={}",
            task.id, task.method, task.level, budget, task.supplied, task.discovers
        );
        let worker = io(Worker::spawn(&self.binary, dir, task, budget, cursor))?;
        self.allocated += budget;
        self.reserved += budget;
        self.active.push(worker);
        Ok(())
    }

    fn examine(&mut self, task: &Task, records: Vec<Value>, job: &Path) -> Result<usize> {
        let mut verified_count = 0;
        let label = job.file_name().unwrap().to_string_lossy();
        for record in records {
            if Instant::now() >= self.deadline {
                break;
            }
            let goal = self.config.goal;
            if !worker::estimate(goal, &record)
                .is_some_and(|score| worker::better(score, self.state.best.as_ref()))
            {
                continue;
            }
            self.verification_number += 1;
            let id = format!("verification-{:06}", self.verification_number);
            match worker::verify(&self.binary, goal, task, record, job, &id, self.deadline) {
                Ok(mut proved) => {
                    verified_count += 1;
                    proved.job = label.to_string();
                    println!(
                        "verified best {}={} method={} level={} complete_count={}",
                        goal.metric.name(),
                        proved.value,
                        task.method,
                        task.level,
                        proved.complete_count
                    );
                    write_json(&job.join(format!("{id}.json")), &proved)?;
                    write_json(&self.directory.join("best.json"), &proved)?;
                    self.state.best = Some(proved);
                    self.save()?;
                }
                Err(e) => {
                    if Instant::now() < self.deadline {
                        self.errors += 1;
                    }
                    eprintln!("{} candidate was not accepted: {e}", label);
                    let mut log = io(OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(job.join("verification-errors.log")))?;
                    io(writeln!(log, "{e}"))?;
                }
            }
        }
        Ok(verified_count)
    }

    fn poll(&mut self) -> Result<()> {
        let mut index = 0;
        while index < self.active.len() {
            let (done, task, dir, records) = {
                let worker = &mut self.active[index];
                let done = io(worker.poll())?;
                let records = io(worker.drain())?;
                (done, worker.task.clone(), worker.dir.clone(), records)
            };
            self.active[index].candidates += records.len();
            let before = self.errors;
            let accepted = self.examine(&task, records, &dir)?;
            self.active[index].accepted += accepted;
            self.active[index].verification_errors += self.errors - before;
            if let Some(status) = done {
                let worker = self.active.swap_remove(index);
                let successful = status.success() && worker.reported_done;
                if !successful {
                    self.errors += 1;
                }
                let measured = worker.measured_work();
                let charged = if successful {
                    measured.unwrap_or(worker.budget)
                } else {
                    worker.budget
                };
                self.reserved -= worker.budget;
                self.charged += charged;

                let end = worker.start + worker.budget;
                let budget_hit = measured == Some(worker.budget);
                let consumed_all = end == task.quota;
                let counters = &worker.counters;
                let exhausted = successful
                    && !budget_hit
                    && !worker.found_orbit
                    && if task.argument("--points") {
                        worker.fixed_grid_exhausted
                    } else {
                        task.level == 2
                            && task.method != "partial"
                            && counters.get("grid_skips") == Some(&0)
                            && counters.get("sample_skips") == Some(&0)
                    };

                if successful && worker.verification_errors == 0 && Instant::now() < self.deadline {
                    if exhausted {
                        self.state.non_exhaustive.remove(&task.id);
                    } else {
                        self.state.non_exhaustive.insert(task.id.clone());
                    }
                    if task.resumable() && budget_hit && !consumed_all {
                        self.state.cursors.insert(task.id.clone(), end);
                    } else if consumed_all || !budget_hit || worker.found_orbit {
                        self.state.completed.insert(task.id.clone());
                        self.state.cursors.remove(&task.id);
                    }
                }
                write_json(
                    &dir.join("outcome.json"),
                    &json!({
                        "status": if successful && worker.verification_errors == 0 { "finished" } else { "engine_error" },
                        "exit_code":status.code(), "work_unit":worker.work_unit(), "counters":counters,
                        "measured_work":measured, "charged_work":charged, "reservation":worker.budget,
                        "candidate_records":worker.candidates, "accepted_improvements":worker.accepted,
                        "verification_errors":worker.verification_errors,
                        "found_orbit":worker.found_orbit, "finite_space_exhausted":exhausted,
                        "elapsed_ms":worker.launched.elapsed().as_millis()
                    }),
                )?;
                println!(
                    "finished {} {} ({} ms, {} candidates, {} accepted)",
                    task.id,
                    status,
                    worker.launched.elapsed().as_millis(),
                    worker.candidates,
                    worker.accepted
                );
                self.save()?;
            } else {
                index += 1;
            }
        }
        Ok(())
    }

    fn search(&mut self, waves: Vec<Vec<Task>>) -> Result<&'static str> {
        if waves.is_empty() {
            return Ok("no_applicable_engine");
        }
        let task_count: usize = waves.iter().map(Vec::len).sum();
        let mut last = Instant::now();
        let pending = waves
            .into_iter()
            .map(|wave| {
                wave.into_iter()
                    .filter(|job| !self.state.completed.contains(&job.id))
                    .collect::<VecDeque<_>>()
            })
            .filter(|wave| !wave.is_empty())
            .collect::<Vec<_>>();
        let count = pending.len();
        for (wave, mut queue) in pending.into_iter().enumerate() {
            // Keep a chance for a later wave when the budget is tight. The
            // default quota still fits the high-degree retained tail jobs.
            let available = self.available();
            let held = if wave + 1 < count && available > 1 {
                (available / 4).max(1)
            } else {
                0
            };
            let wave_limit = self.charged + available - held;
            if let Some(best) = &self.state.best {
                queue
                    .make_contiguous()
                    .sort_by_key(|task| task.method != best.task.method);
            }
            while !queue.is_empty() || !self.active.is_empty() {
                if self.reached() && !self.config.keep_going {
                    return Ok("target_reached");
                }
                if Instant::now() >= self.deadline {
                    return Ok("time_limit");
                }
                while self.active.len() < self.config.jobs
                    && self.charged + self.reserved < wave_limit
                {
                    let Some(task) = queue.pop_front() else { break };
                    let available = wave_limit - self.charged - self.reserved;
                    let full = self.remaining_quota(&task);
                    let wanted = full + queue.iter().map(|t| self.remaining_quota(t)).sum::<u64>();
                    let grant = if wanted <= available {
                        full
                    } else {
                        full.min(available.div_ceil(queue.len() as u64 + 1))
                    };
                    self.launch(task, grant)?;
                }
                if self.active.is_empty() {
                    if self.available() == 0 {
                        return Ok("work_budget");
                    }
                    break;
                }
                self.poll()?;
                if self.reached() && !self.config.keep_going {
                    return Ok("target_reached");
                }
                if last.elapsed() >= Duration::from_secs(2) {
                    println!(
                        "progress elapsed={:.1}s active={} charged={} reserved={} limit={} best={}",
                        self.start.elapsed().as_secs_f64(),
                        self.active.len(),
                        self.charged,
                        self.reserved,
                        self.config.budget,
                        self.state.best.as_ref().map_or(0, |b| b.value)
                    );
                    last = Instant::now();
                }
                if !self.active.is_empty() {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
        if self.errors > 0 && !self.reached() {
            Ok("worker_or_verification_error")
        } else if self.reached() {
            Ok("target_reached")
        } else if self.available() == 0 {
            Ok("work_budget")
        } else if self.state.completed.len() == task_count && self.state.non_exhaustive.is_empty() {
            Ok("finite_space_exhausted")
        } else {
            Ok("bounded_plan_finished")
        }
    }

    fn finish(&mut self, reason: &str) -> Result<()> {
        for mut worker in self.active.drain(..) {
            worker.stop();
            let _ = worker.drain();
            self.reserved -= worker.budget;
            self.charged += worker.budget;
            write_json(
                &worker.dir.join("outcome.json"),
                &json!({
                    "status":"interrupted", "reason":reason, "elapsed_ms":worker.launched.elapsed().as_millis(),
                    "work_unit":worker.work_unit(), "counters":worker.counters,
                    "measured_work":worker.measured_work(), "observed_work":worker.observed_work(),
                    "charged_work":worker.budget,
                    "reservation":worker.budget, "candidate_records":worker.candidates,
                    "accepted_improvements":worker.accepted, "verification_errors":worker.verification_errors
                }),
            )?;
        }
        self.save()?;
        let reached = self.reached();
        let status = match reason {
            "coordinator_error" => "internal_error",
            _ if self.errors > 0 && !reached => "internal_error",
            "no_applicable_engine" => "no_applicable_engine",
            _ if reached => "target_reached",
            _ if self.state.best.is_some() => "verified_below_target",
            _ => "bounded_search_unsuccessful",
        };
        let summary = json!({
            "status":status,
            "termination":reason, "target_reached":reached,
            "configuration":self.config, "allocated_budget":self.allocated, "charged_work":self.charged,
            "job_count":self.job_number, "errors":self.errors,
            "elapsed_ms":self.start.elapsed().as_millis(), "best":self.state.best,
            "verification_attempts":self.verification_number,
            "run_directory":self.directory, "completed":self.state.completed,
        });
        write_json(&self.directory.join("summary.json"), &summary)?;
        match status {
            "no_applicable_engine" => {
                println!("No engine applies to the requested degree, metric and strategy.")
            }
            "internal_error" => println!(
                "The search encountered an execution or verification error. See the job logs."
            ),
            "verified_below_target" | "bounded_search_unsuccessful" => println!(
                "No witness reached the target within these inputs and limits. This gives no general nonexistence result."
            ),
            _ => (),
        }
        println!("{summary}");
        Ok(())
    }
}

pub fn run(raw: Vec<String>) -> Result<()> {
    if raw.iter().any(|s| s == "--help" || s == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let (config, from, parent, mut state) = options(raw)?;
    let start = Instant::now();
    let deadline = start + Duration::from_secs_f64(config.seconds);
    let directory = new_directory(&parent, config.goal)?;
    let binary = io(std::env::current_exe())?;
    write_json(
        &directory.join("run.json"),
        &json!({
            "configuration":config, "resumed_from":from, "version":env!("CARGO_PKG_VERSION"),
            "build_id":checkpoint::BUILD_ID,
            "manuscript_certificates":cfg!(feature = "manuscript-certificates")
        }),
    )?;
    println!("search directory={}", directory.display());
    if let Some(saved) = state.best.take() {
        let mut verified = worker::verify(
            &binary,
            config.goal,
            &saved.task,
            saved.certificate,
            &directory,
            "inherited",
            deadline,
        )
        .map_err(|e| format!("checkpoint incumbent failed exact reverification: {e}"))?;
        require(
            (verified.value, verified.complete_count) == (saved.value, saved.complete_count),
            "checkpoint incumbent value differs from its exact certificate",
        )?;
        verified.origin = Origin::InheritedReverified;
        verified.reproduction_level = None;
        verified.job = "inherited".into();
        write_json(&directory.join("best.json"), &verified)?;
        state.best = Some(verified);
    }
    let waves = waves(&config)?;
    let mut session = Session {
        config,
        state,
        directory,
        binary,
        start,
        deadline,
        allocated: 0,
        reserved: 0,
        charged: 0,
        errors: 0,
        job_number: 0,
        verification_number: 0,
        active: Vec::new(),
    };
    session.save()?;
    let reason = match session.search(waves) {
        Ok(reason) => reason,
        Err(error) => {
            session.finish("coordinator_error")?;
            return Err(error);
        }
    };
    session.finish(reason)?;
    require(
        session.errors == 0 || session.reached(),
        "search worker or verification failed; see run logs",
    )
}
