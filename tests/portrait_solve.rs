use std::process::Command;
#[test]
fn five_vertex_cubic() {
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args([
            "portrait-solve",
            "--json",
            "--coordinates",
            "0,1,2,-1",
            "--next",
            "0,4,2,2,4",
            "--critical",
            "1,3",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        v["results"]["accepted"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["polynomial"] == serde_json::json!(["0", "-3", "0", "1"]))
    );
}

#[test]
fn target_scan_recovers_complete_graph() {
    let key = "complete/adyn-fg1/ordinary/[(())][(())][()][()]";
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args([
            "portrait-scan",
            "--json",
            "--grid",
            "4/3,1/3",
            "--signature",
            key,
            "--budget",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["prefixes"].as_u64().unwrap() <= 2);
    let c: adyn::certificate::Certificate =
        serde_json::from_value(v["results"]["complete_graphs"][0].clone()).unwrap();
    c.verify().unwrap();
    if let adyn::certificate::Certificate::CompleteGraph {
        points, successors, ..
    } = c
    {
        assert_eq!(
            adyn::signature::projective(&points, &successors, false, true).unwrap(),
            key
        );
    } else {
        panic!("expected complete graph")
    }
}
