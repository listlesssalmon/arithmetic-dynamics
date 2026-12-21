//! Build unlabelled cycle-decorated rooted forests by adding a bare cycle
//! component or grafting one leaf. Deleting a leaf or a bare cycle proves
//! coverage by induction. Canonicalise after each augmentation.
use crate::{Result, require, signature};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Serialize)]
pub struct Candidate {
    pub signature: String,
    pub finite_successors: Vec<usize>,
    pub projective_count: usize,
    pub finite_cycles: Vec<usize>,
    pub maximum_tail: usize,
    pub known: bool,
}
pub fn enumerate(degree: usize, max: usize, known: &BTreeSet<String>) -> Result<Vec<Candidate>> {
    candidates(degree, max, known, true)
}
pub fn candidates(
    degree: usize,
    max: usize,
    known: &BTreeSet<String>,
    complete: bool,
) -> Result<Vec<Candidate>> {
    require(
        (2..=128).contains(&degree) && max <= 9,
        "supported range: degree 2..128, up to nine finite vertices",
    )?;
    let mut sizes = vec![BTreeMap::from([(String::new(), Vec::<usize>::new())])];
    for n in 1..=max {
        let mut layer = BTreeMap::new();
        let mut insert = |f: Vec<usize>| -> Result<()> {
            layer.entry(signature::encode(&f, None)?).or_insert(f);
            Ok(())
        };
        for (k, parents) in sizes.iter().enumerate() {
            for f in parents.values() {
                let mut g = f.clone();
                g.extend((k..n).map(|i| if i + 1 == n { k } else { i + 1 }));
                insert(g)?;
                if k + 1 == n {
                    for j in 0..k {
                        if f.iter().filter(|&&x| x == j).count() < degree {
                            let mut g = f.clone();
                            g.push(j);
                            insert(g)?;
                        }
                    }
                }
            }
        }
        sizes.push(layer);
    }
    let mut out = Vec::new();
    for f in sizes.into_iter().flat_map(|m| m.into_values()) {
        let n = f.len();
        if complete
            && degree == 3
            && (0..n)
                .filter(|&i| f.iter().filter(|&&x| x == i).count() == 2)
                .count()
                > 2
        {
            continue;
        }
        let mut cycles = BTreeMap::new();
        let mut tail = 0;
        for start in 0..n {
            let mut path = Vec::new();
            let mut j = start;
            while !path.contains(&j) {
                path.push(j);
                j = f[j];
            }
            let k = path.iter().position(|&i| i == j).unwrap();
            tail = tail.max(k);
            cycles.insert(*path[k..].iter().min().unwrap(), path.len() - k);
        }
        let mut lengths: Vec<_> = cycles.into_values().collect();
        lengths.sort();
        // Mobius inversion of deg(f^k-x) gives the formal-period degree.
        let mut formal = vec![0u128; n + 1];
        for k in 1..=n {
            formal[k] = (degree as u128).pow(k as u32)
                - (1..k)
                    .filter(|j| k % j == 0)
                    .map(|j| formal[j])
                    .sum::<u128>();
        }
        if lengths
            .iter()
            .any(|&k| (k * lengths.iter().filter(|&&j| j == k).count()) as u128 > formal[k])
        {
            continue;
        }
        let mut projective = f.clone();
        projective.push(n);
        let signature = format!("complete/{}", signature::encode(&projective, None)?);
        out.push(Candidate {
            known: known.contains(&signature),
            signature,
            finite_successors: f,
            projective_count: n + 1,
            finite_cycles: lengths,
            maximum_tail: tail,
        });
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cubic_double_fibre_filter_only_applies_to_complete_graphs() {
        let key = "complete/adyn-fg1/ordinary/[(())][(())][(())][()]";
        for complete in [false, true] {
            let shapes = candidates(3, 6, &BTreeSet::new(), complete).unwrap();
            assert_eq!(shapes.iter().any(|s| s.signature == key), !complete);
        }
    }
    #[test]
    fn small_cubics() {
        let rows = enumerate(3, 5, &BTreeSet::new()).unwrap();
        assert_eq!(
            (1..=6)
                .map(|n| rows.iter().filter(|r| r.projective_count == n).count())
                .collect::<Vec<_>>(),
            [1, 1, 3, 7, 17, 41]
        );
    }
}
