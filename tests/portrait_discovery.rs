use adyn::certificate::Certificate;
use serde_json::{Value, json};
use std::{fs, process::Command};

fn run(args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn known_seed_can_expand_and_its_complete_class_is_unique() {
    let dir = std::env::temp_dir().join(format!("adyn-discover-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let certificate = dir.join("seed.json");
    let catalog = dir.join("reference.json");
    let cert = certificate.to_str().unwrap();
    let cat = catalog.to_str().unwrap();
    run(&["points", "2*x^3+3*x^2-1", "--certificate", cert]);
    run(&["catalogue", "import", cat, cert]);
    let key = "complete/adyn-fg1/ordinary/[(())(())][()][()]";
    let base = [
        "portrait-scan",
        cat,
        "--signature",
        key,
        "--grid",
        "-2,3",
        "--count",
        "10",
    ];
    let targeted = run(&[&base[..1], &base[2..]].concat());
    assert_eq!(targeted["results"]["complete_graphs"], json!([]));
    assert!(targeted["results"]["larger_graphs"].as_u64().unwrap() > 0);
    assert_eq!(run(&base)["prefixes"], 0);
    let discover = [&base[..], &["--discover"]].concat();
    let r = run(&discover);
    assert_eq!(r["prefixes"], 2);
    assert_eq!(r["results"]["duplicates"], 1);
    let complete = &r["results"]["complete_graphs"];
    assert_eq!(complete.as_array().unwrap().len(), 1);
    assert_eq!(complete[0]["points"].as_array().unwrap().len(), 7);
    assert_eq!(
        r["results"]["accepted"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    serde_json::from_value::<Certificate>(complete[0].clone())
        .unwrap()
        .verify()
        .unwrap();
    fs::write(cert, serde_json::to_vec(&r).unwrap()).unwrap();
    run(&["catalogue", "import", cat, cert]);
    assert_eq!(run(&discover)["results"]["complete_graphs"], json!([]));
    let filters = [
        "catalogue",
        "list",
        cat,
        "--degree",
        "3",
        "--min-points",
        "6",
        "--max-points",
        "6",
        "--max-cycle",
        "2",
        "--max-tail",
        "1",
        "--periodic-points",
        "4",
        "--largest-component",
        "4",
    ];
    assert_eq!(run(&filters)[0]["signature"], key);
    for (flag, value) in [
        ("--degree", "2"),
        ("--min-points", "7"),
        ("--max-points", "5"),
        ("--max-cycle", "1"),
        ("--max-tail", "0"),
        ("--periodic-points", "3"),
        ("--largest-component", "1"),
    ] {
        let mut fail = filters;
        let i = fail.iter().position(|s| *s == flag).unwrap();
        fail[i + 1] = value;
        if flag == "--min-points" {
            fail[8] = "8";
        } // keep a valid interval
        if flag == "--max-points" {
            fail[6] = "1";
        }
        assert_eq!(run(&fail), json!([]));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn height_grid_is_reproducible_and_grid_failures_are_local() {
    let args = [
        "portrait-scan",
        "--discover",
        "--height",
        "2",
        "--budget",
        "500",
        "--grid-limit",
        "20",
        "--count",
        "100",
        "--seed",
        "42",
    ];
    let r = run(&args);
    let mut explicit = args;
    explicit[2] = "--grid";
    explicit[3] = "0,1,-2,-1,-1/2,1/2,2,2/2,-2/2";
    assert_eq!(r, run(&explicit));
    assert_eq!(r, run(&args));
    assert_eq!(r["seed_portraits_examined"], 41);
    assert!(
        r["unresolved_reasons"]["enumeration grid limit"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(
        !r["results"]["complete_graphs"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(r["status"], "candidate_budget");
    for unresolved in r["results"]["unresolved"].as_array().unwrap() {
        serde_json::from_value::<Certificate>(unresolved[0].clone())
            .unwrap()
            .verify()
            .unwrap();
    }
}
