use adyn::certificate::Certificate;
use std::process::Command;
fn run(args: &[&str]) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .arg("fibre")
        .arg("--json")
        .args(args)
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
fn split_cubics_and_rational_extension() {
    let pte = run(&["pte", "--roots", "-3/2,1/2,1", "--support", "3/2,-1/2,-1,0"]);
    let cert: Certificate = serde_json::from_value(pte[0].clone()).unwrap();
    cert.verify().unwrap();
    let raised = run(&[
        "raise",
        "--roots",
        "-3/2,1/2,1",
        "--support",
        "3/2,-1/2,-1,0",
        "--min-points",
        "7",
        "--workers",
        "2",
    ]);
    let cert: Certificate =
        serde_json::from_value(raised["results"]["accepted"][0].clone()).unwrap();
    cert.verify().unwrap();
    let stopped = run(&[
        "affine",
        "--roots",
        "0,1",
        "--support",
        "-2,-1,2",
        "--workers",
        "4",
        "--budget",
        "1",
        "--min-points",
        "7",
    ]);
    assert_eq!(stopped["candidates"], 1);
    assert_eq!(stopped["results"]["accepted"].as_array().unwrap().len(), 0);
}

#[test]
fn extra_preimages_do_not_change_the_assignment_space() {
    // P=x(x-1), F=P-1: 0 and 1 reach -1, which maps to 1.
    // The extra coordinate 2 maps to 1 as well.
    let base = [
        "affine",
        "--roots",
        "0,1",
        "--support",
        "-1",
        "--count",
        "100",
        "--min-points",
        "5",
    ];
    let first = run(&base);
    let mut args = base.to_vec();
    args.extend(["--preimages", "2"]);
    let second = run(&args);
    assert_eq!(first["candidates"], second["candidates"]);
    assert_eq!(first["results"]["accepted"].as_array().unwrap().len(), 0);
    assert!(
        second["results"]["accepted"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["polynomial"] == serde_json::json!(["-1", "-1", "1"]))
    );
}

#[test]
fn raised_fibre_counts_infinity_at_the_inclusive_boundary() {
    let mut args = [
        "raise",
        "--roots",
        "-26,-21,-16,-13,-11,-6,-3,3,6,11,13,16,21,26",
        "--support",
        "-14,-9,-4,-1,1,9,14,44",
        "--count",
        "10",
        "--min-points",
        "23",
    ];
    let report = run(&args);
    assert_eq!(report["candidates"], 66);
    let hits = report["results"]["accepted"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["points"].as_array().unwrap().len(), 22);
    let cert: Certificate = serde_json::from_value(hits[0].clone()).unwrap();
    cert.verify().unwrap();
    args[8] = "24";
    assert_eq!(run(&args)["results"]["accepted"], serde_json::json!([]));
}
