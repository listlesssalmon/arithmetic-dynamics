use adyn::{
    arithmetic::Q,
    discovery::{self as d, Constraint, Pencil},
    parse::polynomial as poly,
    pte_library as pte, research,
};
use serde_json::{Value, json};
use std::process::Command;
fn cli(args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn thresholds() {
    let base = ["fibre", "raise", "--roots", "-1,1", "--support", "-2,2,3"];
    let run = cli(&[&base[..], &["--min-complete-points", "8"]].concat());
    assert!(
        run["results"]["complete_graphs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["points"].as_array().unwrap().len() == 7)
    );
    let run = cli(&[&base[..], &["--min-seed-points", "8"]].concat());
    assert_eq!(run["results"]["accepted"], json!([]));
    let run = cli(&[
        &base[..],
        &["--min-complete-points", "8", "--grid-limit", "1"],
    ]
    .concat());
    assert!(!run["results"]["unresolved"].as_array().unwrap().is_empty());
    let help = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args(["fibre", "raise", "--help"])
        .output()
        .unwrap();
    assert!(
        help.status.success()
            && String::from_utf8_lossy(&help.stdout).contains("min-complete-points")
    );
}
#[test]
fn roots() {
    assert_eq!(cli(&["inspect", "x^2-29/16"])["root_status"], "complete");
    assert!(
        cli(&["inspect", "x^2+10000000001"])["root_status"]
            .as_str()
            .unwrap()
            .contains("incomplete")
    );
    assert!(
        cli(&["inspect", "x"])["root_status"]
            .as_str()
            .unwrap()
            .contains("all rationals")
    );
}
#[test]
fn families() {
    for n in (2..=10).chain([12]) {
        let rows = pte::known(n).unwrap();
        let keys: std::collections::BTreeSet<_> = rows.iter().map(|p| p.key().unwrap()).collect();
        assert_eq!(keys.len(), rows.len());
    }
    for n in [6, 8] {
        let rows = pte::family(n, 4).unwrap();
        assert!(rows.len() > 1);
        for pair in rows {
            let mut other = pair.clone();
            std::mem::swap(&mut other.a, &mut other.b);
            for v in other.a.iter_mut().chain(&mut other.b) {
                *v = &Q::from(2) - &(&Q::from(3) * v);
            }
            assert_eq!(other.key().unwrap(), pair.key().unwrap());
            let [a, b] = d::orientations(&pair).unwrap();
            assert_ne!(a.pencil.v, b.pencil.v);
        }
    }
}
#[test]
fn constraints() {
    let pencil = Pencil {
        u: poly("x").unwrap(),
        v: poly("x^2-1").unwrap(),
    };
    assert_eq!(pencil.arrow(&1.into(), &1.into()), Constraint::Always);
    assert_eq!(pencil.arrow(&1.into(), &2.into()), Constraint::Impossible);
    assert_eq!(
        pencil.arrow(&0.into(), &2.into()),
        Constraint::Parameter((-2).into())
    );
    let run = cli(&[
        "search",
        "points",
        "--degree",
        "3",
        "--source",
        "known",
        "--min-points",
        "8",
        "--grid",
        "0,4",
        "--count",
        "100",
    ]);
    assert!(
        run["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["origin"]["parameter"] == "3"
                && row["origin"]["inputs"] == json!(["0", "4"])
                && row["meets_objective"] == true)
    );
}
#[test]
fn orbit_and_analysis() {
    let run = cli(&[
        "search",
        "orbit",
        "--degree",
        "2",
        "--preperiod",
        "2",
        "--period",
        "3",
        "--grid",
        "-29/16",
        "--min-periodic",
        "3",
        "--min-component",
        "8",
    ]);
    assert!(
        run["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["meets_objective"] == true
                && r["certificate"]["points"].as_array().unwrap().len() == 8)
    );
    let a = cli(&["analyse", "x^2-29/16", "--target", "-5/4"]);
    assert_eq!(a["backward_layers"][1], json!(["-3/4", "3/4"]));
    assert_eq!(a["centred_parity"], "even");
    assert_eq!(a["projective_count"], 9);
}
#[test]
fn merge_and_retry() {
    let f = poly("x^2").unwrap();
    let merged = research::merge([
        d::invariant(&f, vec![0.into()]),
        d::invariant(&f, vec![1.into()]),
    ])
    .unwrap();
    assert_eq!(merged.len(), 1);
    let run = research::retry(merged, 1);
    assert_eq!(run.findings[0].seed_projective, 3);
    assert_eq!(run.unresolved, 1);
    let run = research::retry(vec![run.findings[0].certificate.clone()], 100);
    assert_eq!(run.unresolved, 0);
    run.findings[0].certificate.verify().unwrap();
}
#[test]
fn ledger_and_offset() {
    let dir = std::env::temp_dir().join(format!("adyn-discovery-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("runs.jsonl");
    let path = file.to_str().unwrap();
    let args = [
        "search",
        "points",
        "--degree",
        "3",
        "--grid",
        "0,4",
        "--source",
        "known",
        "--min-points",
        "90",
        "--grid-limit",
        "1",
        "--ledger",
        path,
    ];
    let first = cli(&[&args[..], &["--budget", "2"]].concat());
    assert_eq!(first["matched"], 0);
    assert_eq!(first["next_offset"], 2);
    let second = cli(&[&args[..], &["--offset", "2", "--budget", "2"]].concat());
    assert_eq!(second["findings"][0]["origin"]["index"], 2);
    assert_eq!(
        cli(&["research", "history", path])
            .as_array()
            .unwrap()
            .len(),
        2
    );
    cli(&["research", "retry", path, "--grid-limit", "100000"]);
    let rows = cli(&["research", "export", path]);
    assert!(!rows.as_array().unwrap().is_empty());
    for row in rows.as_array().unwrap() {
        let cert: adyn::certificate::Certificate = serde_json::from_value(row.clone()).unwrap();
        cert.verify().unwrap();
    }
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn decomposition_and_embedding() {
    let f = poly("3*(x^2+2*x+3)^3-5*(x^2+2*x+3)+7").unwrap();
    let factors = adyn::analysis::decompositions(&f);
    assert!(
        factors
            .iter()
            .any(|(g, h)| h.degree() == 2 && g.compose(h) == f)
    );
    assert!(adyn::analysis::decompositions(&poly("x^4+x").unwrap()).is_empty());
    let mut goal = d::Objective {
        portrait: vec![1, 0, 1],
        ..Default::default()
    };
    let p = adyn::parse::list("-1,0,1").unwrap();
    let s = adyn::parse::list("0,-1,0").unwrap();
    assert!(goal.matches(&p, &s));
    goal.portrait = vec![1, 2, 0];
    assert!(!goal.matches(&p, &s));
}
#[test]
fn elementary_and_symmetric() {
    for n in 2..=4 {
        assert!(!pte::family(n, 4).unwrap().is_empty());
    }
    let rows = cli(&[
        "search",
        "points",
        "--degree",
        "3",
        "--symmetry",
        "odd",
        "--budget",
        "10",
    ]);
    assert!(rows["matched"].as_u64().unwrap() > 0);
    for row in rows["findings"].as_array().unwrap() {
        let f = &row["certificate"]["polynomial"];
        assert_eq!(f[0], "0");
        assert_eq!(f[2], "0");
    }
    let trial = cli(&[
        "search",
        "points",
        "--degree",
        "3",
        "--base",
        "x",
        "--preserve",
        "-1,0,1",
        "--grid",
        "1,2",
    ]);
    assert!(trial["matched"].as_u64().unwrap() > 0);
}
#[test]
fn learn_from_graph() {
    let base = poly("x^2-29/16").unwrap();
    let cert = d::complete(&base, 100).unwrap();
    let sources = d::perturbations(&cert, 4).unwrap();
    assert!(
        sources
            .iter()
            .any(|s| s.origin["preserve"].as_array().unwrap().len() == 3)
    );
    for src in sources {
        let f = src.pencil.at(&2.into());
        assert_eq!(f.degree(), 4);
        let xs: Vec<Q> = serde_json::from_value(src.origin["preserve"].clone()).unwrap();
        for x in xs {
            assert_eq!(f.eval(&x), base.eval(&x));
        }
    }
    let report = cli(&[
        "search",
        "points",
        "--degree",
        "4",
        "--from",
        "x^2-29/16",
        "--budget",
        "3",
    ]);
    assert_eq!(report["examined"], 3);
}
