//! Coordinate-free projective functional graph signatures.
use crate::{Result, arithmetic::Q, require};
use std::collections::{BTreeMap, VecDeque};

/// Balanced parentheses delimit rooted trees, brackets delimit directed cycles.
pub fn encode(next: &[usize], mark: Option<usize>) -> Result<String> {
    let n = next.len();
    require(
        next.iter().all(|&j| j < n) && mark.is_none_or(|j| j < n),
        "invalid vertex index",
    )?;
    let mut degree = vec![0; n];
    for &j in next {
        degree[j] += 1
    }
    let mut queue: VecDeque<_> = (0..n).filter(|&i| degree[i] == 0).collect();
    let mut children = vec![Vec::<String>::new(); n];
    let tree = |i: usize, children: &mut [Vec<String>]| {
        let mut sub = std::mem::take(&mut children[i]);
        sub.sort();
        format!(
            "({}{})",
            if mark == Some(i) { "*" } else { "" },
            sub.concat()
        )
    };
    while let Some(i) = queue.pop_front() {
        let j = next[i];
        let t = tree(i, &mut children);
        children[j].push(t);
        degree[j] -= 1;
        if degree[j] == 0 {
            queue.push_back(j)
        }
    }
    let mut components = Vec::new();
    for i in 0..n {
        if degree[i] == 0 {
            continue;
        }
        let mut cycle = Vec::new();
        let mut j = i;
        while degree[j] > 0 {
            degree[j] = 0;
            cycle.push(tree(j, &mut children));
            j = next[j]
        }
        let len = cycle.len();
        let start = (0..len)
            .min_by(|&a, &b| {
                (0..len)
                    .map(|k| &cycle[(a + k) % len])
                    .cmp((0..len).map(|k| &cycle[(b + k) % len]))
            })
            .unwrap();
        cycle.rotate_left(start);
        components.push(format!("[{}]", cycle.concat()));
    }
    components.sort();
    Ok(format!(
        "adyn-fg1/{}/{}",
        if mark.is_some() { "marked" } else { "ordinary" },
        components.concat()
    ))
}
pub fn projective(points: &[Q], successors: &[Q], marked: bool, complete: bool) -> Result<String> {
    require(
        points.len() == successors.len(),
        "different point and arrow counts",
    )?;
    let ids: BTreeMap<_, _> = points.iter().enumerate().map(|(i, x)| (x, i)).collect();
    require(ids.len() == points.len(), "duplicate vertex")?;
    let mut next: Vec<_> = successors
        .iter()
        .map(|x| ids.get(x).copied().ok_or("open graph"))
        .collect::<std::result::Result<_, _>>()?;
    next.push(points.len());
    Ok(format!(
        "{}/{}",
        if complete {
            "complete"
        } else {
            "invariant-subset"
        },
        encode(&next, marked.then_some(points.len()))?
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directed_necklace() {
        let f = [1, 2, 0, 1, 2, 2];
        let r = [2, 0, 1, 1, 2, 2];
        assert_ne!(encode(&f, None), encode(&r, None));
    }
    #[test]
    fn independent_small_graphs() {
        let mut classes = BTreeMap::new();
        for k in 0usize..256 {
            let f: Vec<_> = (0..4).map(|i| (k >> (2 * i)) % 4).collect();
            let mut brute = Vec::new();
            for a in 0..4 {
                for b in 0..4 {
                    for c in 0..4 {
                        for d in 0..4 {
                            let p = [a, b, c, d];
                            if (0..4).all(|x| p.contains(&x)) {
                                let rep: Vec<_> = p
                                    .iter()
                                    .map(|&x| p.iter().position(|&y| y == f[x]).unwrap())
                                    .collect();
                                if brute.is_empty() || rep < brute {
                                    brute = rep
                                }
                            }
                        }
                    }
                }
            }
            let code = encode(&f, None).unwrap();
            assert_eq!(classes.entry(brute).or_insert(code.clone()), &code);
        }
        assert_eq!(
            classes.len(),
            classes
                .values()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
    }
}
