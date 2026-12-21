use adyn::{graph, parse, signature};
use std::{collections::BTreeSet, hint::black_box, time::Instant};
#[test]
#[ignore = "release timing harness"]
fn operations() {
    let f = parse::polynomial("(x^5-125*x^3+3004*x)/720").unwrap();
    let g = graph::enumerate(&f, 10000).unwrap();
    let now = Instant::now();
    let n = 20000;
    let key = || signature::projective(&g.points, &g.successors, false, true).unwrap();
    for _ in 0..n {
        black_box(key());
    }
    println!(
        "quintic projective signature: {:?} per call",
        now.elapsed() / n
    );
    let mut set = BTreeSet::from([(5, key())]);
    let q = (5, key());
    let now = Instant::now();
    for _ in 0..n {
        black_box(set.contains(black_box(&q)));
    }
    println!(
        "one-entry catalogue key lookup: {:?} per call",
        now.elapsed() / n
    );
    let now = Instant::now();
    for _ in 0..n {
        black_box(set.insert((5, key())));
    }
    println!(
        "signature + duplicate insertion: {:?} per call",
        now.elapsed() / n
    );
}
