use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct RunRoot(PathBuf);

impl RunRoot {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "arithmetic-search-{label}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for RunRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(root: &Path, params: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_arithmetic-dynamics"))
        .arg("search")
        .args(params)
        .arg("--output")
        .arg(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    serde_json::from_str(stdout.lines().last().unwrap()).unwrap()
}

fn saved(result: &Value, filename: &str) -> Value {
    let root = Path::new(result["run_directory"].as_str().unwrap());
    serde_json::from_str(&fs::read_to_string(root.join(filename)).unwrap()).unwrap()
}

#[test]
fn unified_search_recovers_a_witness_from_unordered_nodes() {
    let root = RunRoot::new("orbit");
    let result = run(&root.0, &["--degree", "5", "--period", "8"]);
    assert_eq!(result["status"], "target_reached");
    assert_eq!(result["best"]["task"]["level"], 3);
    assert_eq!(result["best"]["value"], 8);
    let task = saved(&result, "job-0001/job.json");
    assert!(task["task"]["supplied"]["nodes"].is_string());
    assert!(task["task"]["supplied"].get("orbit").is_none());
    assert_eq!(saved(&result, "best.json"), result["best"]);
}

#[test]
fn unified_search_resumes_a_completed_fibre_slice_in_a_new_directory() {
    let root = RunRoot::new("resume");
    let first = run(
        &root.0,
        &[
            "--degree",
            "3",
            "--points",
            "12",
            "--strategy",
            "reproduce",
            "--budget",
            "1",
            "--jobs",
            "1",
        ],
    );
    assert_eq!(first["status"], "verified_below_target");
    assert_eq!(first["termination"], "work_budget");
    assert_eq!(first["best"]["value"], 7);
    let source = first["run_directory"].as_str().unwrap();
    let second = run(&root.0, &["--resume", source, "--budget", "1000"]);
    assert_ne!(source, second["run_directory"]);
    assert_eq!(second["best"]["value"], 12);
    assert_eq!(second["best"]["task"]["level"], 2);
    assert_eq!(saved(&second, "job-0001/job.json")["start"], 1);
    assert_eq!(saved(&first, "summary.json"), first);
}

#[test]
fn unified_search_enforces_a_wall_clock_limit_and_preserves_logs() {
    let root = RunRoot::new("timeout");
    let result = run(
        &root.0,
        &[
            "--degree",
            "13",
            "--tail",
            "15",
            "--strategy",
            "reproduce",
            "--jobs",
            "1",
            "--seconds",
            "1",
        ],
    );
    assert_eq!(result["termination"], "time_limit");
    assert_eq!(result["status"], "bounded_search_unsuccessful");
    assert_eq!(
        saved(&result, "job-0001/outcome.json")["status"],
        "interrupted"
    );
}

#[test]
fn exploration_finds_an_orbit_beyond_the_manuscript_degrees() {
    let root = RunRoot::new("extension");
    let result = run(
        &root.0,
        &["--degree", "16", "--tail", "16", "--strategy", "explore"],
    );
    assert_eq!(result["status"], "target_reached");
    assert_eq!(result["best"]["task"]["level"], 4);
    assert_eq!(
        result["best"]["task"]["supplied"]["source"],
        "elementary binomial interpolation"
    );
}

#[test]
fn conflicting_metrics_are_rejected() {
    let output = Command::new(env!("CARGO_BIN_EXE_arithmetic-dynamics"))
        .args(["search", "--degree", "3", "--points", "12", "--period", "5"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("exactly one"));
}

#[test]
fn continuing_from_an_achieved_target_seeks_a_higher_count() {
    let root = RunRoot::new("continue");
    let first = run(
        &root.0,
        &[
            "--degree",
            "3",
            "--points",
            "7",
            "--budget",
            "1",
            "--strategy",
            "reproduce",
        ],
    );
    assert_eq!(first["best"]["value"], 7);
    let next = run(
        &root.0,
        &[
            "--resume",
            first["run_directory"].as_str().unwrap(),
            "--budget",
            "1000",
            "--continue",
        ],
    );
    assert_eq!(next["best"]["value"], 12);
    assert_eq!(next["configuration"]["keep_going"], true);
}

fn reject(args: &[&str], expected: &str) {
    let result = Command::new(env!("CARGO_BIN_EXE_arithmetic-dynamics"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&result.stderr).contains(expected),
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn incompatible_or_malformed_cli_arguments_are_rejected() {
    for (args, error) in [
        (
            &["verify", "--degree", "3", "--coeff", "0,-2,2"][..],
            "--degree differs",
        ),
        (&["verify", "--coeff", "0,,1"][..], "empty entry"),
        (
            &["verify", "--coeff", "0,0,1", "--orbit", "0,1,2"][..],
            "unsupported option --orbit",
        ),
        (
            &["verify", "--coeff", "0,0,1", "--growth", "2"][..],
            "--growth requires",
        ),
        (
            &["multiple", "--degree", "2", "--sets", "1,2"][..],
            "at least two fibres",
        ),
        (
            &["multiple", "--degree", "3", "--norms", "2210"][..],
            "supported only",
        ),
        (
            &[
                "partial",
                "--degree",
                "4",
                "--roots",
                "-3,-1,1,3",
                "--second",
                "0,2",
            ][..],
            "common nonzero level",
        ),
        (
            &["cycle", "--degree", "2", "--points", "0,1,2", "--span", "4"][..],
            "unless generating",
        ),
        (
            &[
                "pte",
                "--degree",
                "3",
                "--generate",
                "1",
                "--a",
                "1,2,3",
                "--b",
                "4,5,6",
            ][..],
            "with --generate",
        ),
    ] {
        reject(args, error);
    }
}

#[test]
fn inherited_witness_has_no_current_reproduction_level() {
    let root = RunRoot::new("inherited");
    let first = run(&root.0, &["--degree", "5", "--period", "8"]);
    let resumed = run(
        &root.0,
        &["--resume", first["run_directory"].as_str().unwrap()],
    );
    assert_eq!(resumed["status"], "target_reached");
    assert_eq!(resumed["job_count"], 0);
    assert_eq!(resumed["best"]["origin"], "inherited_reverified");
    assert!(resumed["best"]["reproduction_level"].is_null());
    assert_eq!(resumed["best"]["certificate"], first["best"]["certificate"]);
}

#[test]
fn malformed_checkpoint_cursor_and_provenance_are_rejected() {
    let root = RunRoot::new("tampered");
    let first = run(
        &root.0,
        &[
            "--degree",
            "3",
            "--points",
            "7",
            "--strategy",
            "reproduce",
            "--budget",
            "1",
            "--jobs",
            "1",
        ],
    );
    let original = saved(&first, "checkpoint.json");
    for (tag, error) in [
        ("cursor", "invalid checkpoint cursor"),
        ("recipe", "provenance differs"),
        ("format", "unsupported checkpoint schema"),
        ("build", "retained inputs differ"),
        ("checksum", "checksum mismatch"),
    ] {
        let mut edited = original.clone();
        match tag {
            "cursor" => edited["state"]["cursors"]["manuscript-cubic"] = 1_000_000_000u64.into(),
            "recipe" => {
                edited["state"]["best"]["task"]["level"] = 4.into();
                edited["state"]["best"]["task"]["supplied"]["source"] = "edited".into();
                edited["state"]["best"]["certificate"]["level"] = 4.into();
            }
            "format" => edited["schema"] = 1.into(),
            "build" => edited["build"] = "changed".into(),
            _ => edited["state"]["best"]["certificate"]["finite_points"][0] = "1234".into(),
        }
        let dir = root.0.join(tag);
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("checkpoint.json"),
            serde_json::to_vec(&edited).unwrap(),
        )
        .unwrap();
        reject(&["search", "--resume", dir.to_str().unwrap()], error);
    }
}

#[test]
fn unavailable_engine_and_elementary_fallback_are_distinct() {
    let root = RunRoot::new("coverage");
    let unavailable = run(&root.0, &["--degree", "25", "--tail", "26"]);
    assert_eq!(unavailable["termination"], "no_applicable_engine");
    assert_eq!(unavailable["status"], "no_applicable_engine");
    assert_eq!(unavailable["job_count"], 0);
    let found = run(&root.0, &["--degree", "25", "--tail", "1"]);
    assert_eq!(found["status"], "target_reached");
    assert_eq!(found["best"]["task"]["method"], "elementary-tail");
    assert_eq!(found["best"]["value"], 25);
    assert_eq!(found["best"]["origin"], "current_execution");
}

#[test]
fn completed_workers_reclaim_reservations() {
    let root = RunRoot::new("refund");
    let summary = run(
        &root.0,
        &[
            "--degree",
            "3",
            "--points",
            "100",
            "--strategy",
            "reproduce",
            "--budget",
            "300",
            "--jobs",
            "1",
        ],
    );
    let first = saved(&summary, "job-0001/outcome.json");
    let second = saved(&summary, "job-0002/outcome.json");
    assert_eq!(first["reservation"], 100);
    assert!(first["charged_work"].as_u64().unwrap() < 100);
    assert!(second["reservation"].as_u64().unwrap() > 100);
    assert_eq!(first["work_unit"], "candidate_normalisations");
    assert_eq!(summary["status"], "verified_below_target");
}

#[test]
fn small_grid_can_be_replaced_by_a_verified_invariant_set() {
    let output = Command::new(env!("CARGO_BIN_EXE_arithmetic-dynamics"))
        .args([
            "pte",
            "--degree",
            "2",
            "--grid",
            "1",
            "--budget",
            "1",
            "--invariant-fallback",
            "1",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let record: Value =
        serde_json::from_str(text.lines().find(|s| s.starts_with('{')).unwrap()).unwrap();
    assert_eq!(record["lower_bound"], 5);
    assert_eq!(record["invariant_points"].as_array().unwrap().len(), 4);
    assert!(record.get("count").is_none());
}

#[test]
fn build_reports_its_certificate_feature() {
    let result = Command::new(env!("CARGO_BIN_EXE_arithmetic-dynamics"))
        .arg("--version")
        .output()
        .unwrap();
    let flag = format!(
        "manuscript-certificates={}",
        cfg!(feature = "manuscript-certificates")
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains(&flag));
    if !cfg!(feature = "manuscript-certificates") {
        reject(&["verify"], "answer-free build");
    }
}

#[test]
fn tight_retained_job_leaves_work_for_later_search_waves() {
    let root = RunRoot::new("waves");
    let summary = run(
        &root.0,
        &[
            "--degree",
            "13",
            "--tail",
            "16",
            "--budget",
            "100",
            "--seconds",
            "10",
            "--jobs",
            "1",
        ],
    );
    assert!(summary["job_count"].as_u64().unwrap() >= 2);
    assert_eq!(saved(&summary, "job-0001/job.json")["allocated_budget"], 75);
    assert!(summary["charged_work"].as_u64().unwrap() <= 100);
}
