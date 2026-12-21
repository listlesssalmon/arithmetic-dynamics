use adyn::{
    arithmetic::Q,
    discovery,
    pte_library::{self as pte, Pair},
};
use std::{collections::BTreeSet, process::Command};

fn magnitudes(pair: &Pair) -> Vec<Vec<Q>> {
    let mut sides = vec![];
    for side in [&pair.a, &pair.b] {
        let mut v: Vec<_> = side.iter().map(Q::abs).collect();
        v.sort();
        v.dedup();
        sides.push(v);
    }
    sides.sort();
    sides
}

#[test]
fn published_examples() {
    for (size, a, b) in [
        (5, "-8,1,-7,9,5", "8,-1,7,-9,-5"),
        (7, "7,50,-24,-33,13,-51,38", "-7,-50,24,33,-13,51,-38"),
    ] {
        let example = Pair {
            a: adyn::parse::list(a).unwrap(),
            b: adyn::parse::list(b).unwrap(),
            source: String::new(),
            parameter: None,
        };
        let key = example.key().unwrap();
        assert!(
            pte::family(size, 3)
                .unwrap()
                .iter()
                .any(|p| p.key().unwrap() == key)
        );
    }
    for (size, a, b) in [
        (
            10,
            "12,11881,20231,20885,23738",
            "436,11857,20449,20667,23750",
        ),
        (
            12,
            "102257,428496,447858,712866,774217,1019171",
            "224448,264662,570049,652598,795069,1018599",
        ),
    ] {
        let first = pte::family(size, 1).unwrap();
        assert_eq!(
            magnitudes(&first[0]),
            vec![adyn::parse::list(a).unwrap(), adyn::parse::list(b).unwrap()]
        );
    }
}
#[test]
fn inequivalent_verified_pairs() {
    for (size, bound) in [(5, 5), (7, 6), (10, 4), (12, 4)] {
        let pairs = pte::family(size, bound).unwrap();
        assert!(pairs.len() >= 2, "size {size}");
        if size >= 10 {
            assert_eq!(pairs.len(), 4);
        }
        let mut keys = BTreeSet::new();
        for p in pairs {
            assert!(keys.insert(p.key().unwrap()));
            assert!(p.a.iter().chain(&p.b).all(Q::is_integer));
            let [left, right] = discovery::orientations(&p).unwrap();
            for (src, roots, partner) in [(left, &p.a, &p.b), (right, &p.b, &p.a)] {
                let f = src.pencil.at(&0.into());
                assert_eq!(f.degree(), size + 1);
                assert!(roots.iter().all(|x| f.eval(x) == *x));
                assert!(partner.iter().all(|x| f.eval(x).is_zero()));
            }
        }
    }
}
fn run(args: &[&str]) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_adyn"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn integrated() {
    for (n, d) in [("5", "6"), ("7", "8"), ("10", "11"), ("12", "13")] {
        let rows = run(&["pte", "list", "--size", n, "--source", "families"]);
        let count = rows.as_array().unwrap().len();
        assert!(count > 0);
        let r = run(&[
            "search",
            "points",
            "--degree",
            d,
            "--source",
            "families",
            "--grid",
            "0",
            "--budget",
            "2",
            "--grid-limit",
            "1",
        ]);
        assert_eq!(r["settings"]["sources"], 2 * count);
        assert_eq!(r["examined"], 2);
        for row in r["findings"].as_array().unwrap() {
            let c: adyn::certificate::Certificate =
                serde_json::from_value(row["certificate"].clone()).unwrap();
            c.verify().unwrap();
        }
    }
    for args in [
        ["10", "--parameter-height", "2"],
        ["7", "--curve-steps", "1"],
        ["12", "--curve-steps", "13"],
        ["9", "--curve-steps", "2"],
    ] {
        assert!(
            !Command::new(env!("CARGO_BIN_EXE_adyn"))
                .args(["pte", "list", "--source", "families", "--size"])
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
}
