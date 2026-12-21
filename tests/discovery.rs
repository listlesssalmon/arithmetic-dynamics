use adyn::certificate::Certificate;
use serde_json::Value;
use std::process::Command;

fn search(args: &[&str]) -> Value {
    let result = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .arg("search")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}
#[test]
fn discover_and_replay() {
    for (kind, d, length, strategy) in [
        ("cycle", "3", "5", "general"),
        ("tail", "3", "4", "general"),
        ("cycle", "9", "12", "odd"),
        ("cycle", "11", "14", "odd"),
        ("cycle", "15", "18", "odd"),
    ] {
        let report = search(&[
            kind,
            "--degree",
            d,
            "--length",
            length,
            "--strategy",
            strategy,
        ]);
        let cert: Certificate = serde_json::from_value(report["witness"].clone()).unwrap();
        cert.verify().unwrap();
        assert_eq!(report["finite_domain_complete"], false);
    }
}
#[test]
fn bounded_parallel_work() {
    for workers in ["1", "2", "4"] {
        let r = search(&[
            "cycle",
            "--degree",
            "41",
            "--workers",
            workers,
            "--budget",
            "1000",
        ]);
        assert_eq!(r["candidates_examined"], 1000);
        assert_eq!(r["finite_domain_complete"], false);
    }
}
