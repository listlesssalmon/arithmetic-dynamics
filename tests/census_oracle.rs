//! Independent small-size oracle: enumerate labelled functions, then compare
//! projective isomorphism classes with the cycle-and-tree generator.
use std::collections::BTreeSet;
#[test]
fn labelled_cubic_oracle() {
    for n in 0usize..=5 {
        let mut keys = BTreeSet::new();
        for mut code in 0..n.pow(n as u32) {
            let mut f: Vec<_> = (0..n)
                .map(|_| {
                    let j = code % n;
                    code /= n;
                    j
                })
                .collect();
            let indegrees: Vec<_> = (0..n)
                .map(|i| f.iter().filter(|&&j| j == i).count())
                .collect();
            if indegrees.iter().any(|&v| v > 3)
                || indegrees.iter().filter(|&&v| v == 2).count() > 2
                || (0..n).filter(|&i| f[i] == i).count() > 3
            {
                continue;
            }
            f.push(n);
            keys.insert(format!(
                "complete/{}",
                adyn::signature::encode(&f, None).unwrap()
            ));
        }
        let actual = adyn::census::enumerate(3, n, &BTreeSet::new())
            .unwrap()
            .into_iter()
            .filter(|r| r.projective_count == n + 1)
            .map(|r| r.signature)
            .collect();
        assert_eq!(keys, actual);
    }
}
