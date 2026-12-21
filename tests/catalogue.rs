use serde_json::Value;
use std::process::Command;
fn run(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
fn data(args: &[&str]) -> Value {
    serde_json::from_str(&run(args)).unwrap()
}
#[test]
fn round_trip_exclusion_and_partial_results() {
    let dir = std::env::temp_dir().join(format!(
        "adyn-cat-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let catalog = dir.join("cat");
    let saved = dir.join("batch");
    let (cat, batch) = (catalog.to_str().unwrap(), saved.to_str().unwrap());
    let base = [
        "search", "cycle", "--degree", "3", "--length", "5", "--bound", "7", "--count", "8",
        "--json",
    ];
    let query = |extra: &[&str]| data(&[base.as_slice(), extra].concat());
    let g = query(&["--unique", "graph", "--certificate", batch]);
    assert_eq!(g["results"]["accepted"].as_array().unwrap().len(), 1);
    assert_eq!(g["results"]["duplicates"], 7);
    let imported = run(&["catalogue", "import", cat, batch, batch]);
    assert!(imported.contains("added 1, duplicates 3, total 1"));
    assert!(imported.contains("Degree 3: 1 added"));
    assert_eq!(
        data(&["catalogue", "import", cat, batch, "--json"]),
        serde_json::json!({"added":0,"duplicates":2,"total":1,"added_by_degree":{}})
    );
    assert!(run(&["catalogue", "count", cat]).contains("Degree 3: 1"));
    let table = run(&["catalogue", "compare", cat, cat]);
    assert_eq!(
        table
            .lines()
            .last()
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["Total", "1", "0", "0"]
    );
    assert_eq!(data(&["catalogue", "count", cat, "--json"])["3"], 1);
    assert_eq!(
        data(&["catalogue", "compare", cat, cat, "--json"])["shared"],
        1
    );
    let export = data(&["catalogue", "export", cat]);
    assert_eq!(export.as_array().unwrap().len(), 1);
    assert_eq!(
        query(&["--novel-against", cat])["results"]["accepted"],
        serde_json::json!([])
    );
    let limited = query(&["--unique", "graph", "--grid-limit", "1"]);
    assert!(limited["results"]["incomplete_graphs"].as_u64().unwrap() > 0);
    assert!(
        limited["results"]["accepted"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let budget = query(&["--budget", "8"]);
    assert_eq!(budget["search"]["status"], "candidate_budget");
    assert!(!budget["results"]["accepted"].as_array().unwrap().is_empty());
    for path in [catalog, saved] {
        std::fs::remove_file(path).unwrap()
    }
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn affine_relabelling_preserves_projective_keys() {
    for mode in ["marked", "ordinary"] {
        let key =
            |p: &str| data(&["points", p, "--signature", mode, "--json"])["signature"].clone();
        assert_eq!(key("x^2-29/16"), key("(x^2-29)/4"));
    }
}
#[test]
fn parallel_workers_share_polynomial_keys() {
    let mut reference = None;
    for w in ["1", "2", "4"] {
        let r = data(&[
            "search",
            "cycle",
            "--degree",
            "3",
            "--length",
            "4",
            "--strategy",
            "odd",
            "--bound",
            "4",
            "--count",
            "30",
            "--workers",
            w,
            "--json",
        ]);
        let results = r["results"]["accepted"].as_array().unwrap();
        let keys: std::collections::BTreeSet<_> = results
            .iter()
            .map(|c| c["polynomial"].to_string())
            .collect();
        assert_eq!(keys.len(), results.len());
        assert_eq!(keys.len(), 12);
        if w != "1" {
            assert!(r["results"]["duplicates"].as_u64().unwrap() > 0);
        }
        assert_eq!(reference.get_or_insert(keys.clone()), &keys);
    }
}
