use crate::{Result, arithmetic::Q, require};
use std::collections::{BTreeMap, BTreeSet};

/// A reusable exact functional portrait. `complete` refers to the finite
/// rational graph; infinity is added by renderers for polynomial degree >= 2.
pub struct Portrait<'a> {
    pub polynomial: &'a str,
    pub degree: usize,
    pub points: &'a [Q],
    pub successors: &'a [Q],
    pub complete: bool,
}

impl Portrait<'_> {
    fn map(&self) -> Result<BTreeMap<Q, Q>> {
        require(
            self.points.len() == self.successors.len(),
            "portrait point and successor lengths differ",
        )?;
        let map: BTreeMap<_, _> = self
            .points
            .iter()
            .cloned()
            .zip(self.successors.iter().cloned())
            .collect();
        require(
            map.len() == self.points.len(),
            "portrait has duplicate points",
        )?;
        require(
            self.successors.iter().all(|q| map.contains_key(q)),
            "portrait successor leaves the invariant set",
        )?;
        Ok(map)
    }

    pub fn text(&self, ascii: bool, concise: bool) -> Result<String> {
        let map = self.map()?;
        let cycles = cycles(&map);
        let mut out = String::new();
        for (number, cycle) in cycles.iter().enumerate() {
            out.push_str(&format!(
                "Component {} (period {}):\n  {} -> {}\n",
                number + 1,
                cycle.len(),
                cycle
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" -> "),
                cycle[0]
            ));
            if !concise {
                out.push_str("\n  Attached trees:\n");
                for root in cycle {
                    out.push_str(&format!("    {root}\n"));
                    draw_children(&map, root, cycle, "      ", ascii, &mut out);
                }
            }
            out.push('\n');
        }
        if self.degree >= 2 {
            out.push_str(&format!(
                "Component {} (period 1):\n  Infinity -> Infinity\n",
                cycles.len() + 1
            ));
        }
        Ok(out)
    }

    pub fn dot(&self) -> Result<String> {
        let map = self.map()?;
        let cycles = cycles(&map);
        let periodic: BTreeSet<_> = cycles.iter().flatten().cloned().collect();
        let status = if self.complete {
            "certified complete rational preperiodic graph"
        } else {
            "certified known invariant set (lower bound)"
        };
        let mut s = String::from(
            "digraph portrait {\n  graph [layout=dot, rankdir=LR, bgcolor=white, fontname=\"serif\", labelloc=t, pack=10, packmode=array_u2, nodesep=0.18, ranksep=0.3];\n  node [shape=circle, fontname=\"serif\", fontsize=11, color=\"#4b5563\", penwidth=1.1];\n  edge [color=\"#6b7280\", arrowsize=0.65];\n",
        );
        let mut cycles = cycles;
        cycles.sort_by_cached_key(|c| {
            std::cmp::Reverse(map.keys().filter(|q| reaches_cycle(&map, q, c)).count())
        });
        for (i, cycle) in cycles.iter().enumerate() {
            s.push_str(&format!(
                "  subgraph cluster_{i} {{ sortv={i}; style=invis;\n"
            ));
            for q in self.points {
                if reaches_cycle(&map, q, cycle) {
                    let id = node_id(q);
                    let style = if periodic.contains(q) {
                        ", style=filled, fillcolor=\"#dbeafe\", color=\"#1d4ed8\", penwidth=1.5"
                    } else {
                        ""
                    };
                    s.push_str(&format!(
                        "    {id} [label=\"{}\"{style}];\n",
                        dot_escape(&q.to_string())
                    ));
                }
            }
            s.push_str("  }\n");
        }
        for (x, y) in &map {
            s.push_str(&format!("  {} -> {};\n", node_id(x), node_id(y)));
        }
        if self.degree >= 2 {
            s.push_str("  subgraph cluster_inf { sortv=999999; style=invis; infinity [label=\"∞\", style=filled, fillcolor=\"#dbeafe\", color=\"#1d4ed8\", penwidth=1.5];\n  } infinity -> infinity;\n");
        }
        s.push_str(&format!(
            "  label=\"{}\\n{} finite, {} projective points — {}\";\n",
            if self.polynomial.len() <= 110 {
                dot_escape(self.polynomial)
            } else {
                format!("Degree-{} polynomial", self.degree)
            },
            self.points.len(),
            self.points.len() + usize::from(self.degree >= 2),
            status
        ));
        s.push_str("}\n");
        Ok(s)
    }
}

fn cycles(map: &BTreeMap<Q, Q>) -> Vec<Vec<Q>> {
    let mut found = BTreeSet::new();
    let mut out = Vec::new();
    for start in map.keys() {
        let mut path = Vec::new();
        let mut positions = BTreeMap::new();
        let mut x = start.clone();
        while !positions.contains_key(&x) && !found.contains(&x) {
            positions.insert(x.clone(), path.len());
            path.push(x.clone());
            x = map[&x].clone();
        }
        if let Some(&at) = positions.get(&x) {
            let mut cycle = path[at..].to_vec();
            let least = cycle.iter().enumerate().min_by_key(|(_, q)| *q).unwrap().0;
            cycle.rotate_left(least);
            found.extend(cycle.iter().cloned());
            out.push(cycle);
        }
    }
    out.sort();
    out
}

fn draw_children(
    map: &BTreeMap<Q, Q>,
    parent: &Q,
    cycle: &[Q],
    prefix: &str,
    ascii: bool,
    out: &mut String,
) {
    let children: Vec<_> = map
        .iter()
        .filter(|(x, y)| *y == parent && !cycle.contains(x))
        .map(|(x, _)| x)
        .collect();
    for (i, child) in children.iter().enumerate() {
        let last = i + 1 == children.len();
        let branch = if ascii {
            if last { "`-- " } else { "|-- " }
        } else if last {
            "└── "
        } else {
            "├── "
        };
        out.push_str(prefix);
        out.push_str(branch);
        out.push_str(&child.to_string());
        out.push('\n');
        let continuation = if last {
            "    "
        } else if ascii {
            "|   "
        } else {
            "│   "
        };
        draw_children(
            map,
            child,
            cycle,
            &format!("{prefix}{continuation}"),
            ascii,
            out,
        );
    }
}

fn reaches_cycle(map: &BTreeMap<Q, Q>, start: &Q, cycle: &[Q]) -> bool {
    let mut x = start.clone();
    for _ in 0..=map.len() {
        if cycle.contains(&x) {
            return true;
        }
        x = map[&x].clone();
    }
    false
}

fn node_id(q: &Q) -> String {
    let mut id = String::from("q_");
    for b in q.to_string().bytes() {
        id.push_str(&format!("{b:02x}"));
    }
    id
}

fn dot_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Interpolate at d+1 fixed coordinates with the last vertex z unknown.
/// Linearity of interpolation gives F_z(x) = A(x) + z B(x).
pub fn eliminate_vertex(
    xs: &[Q],
    next: &[usize],
) -> Result<(
    crate::polynomial::Polynomial,
    crate::polynomial::Polynomial,
    crate::polynomial::Polynomial,
)> {
    use crate::polynomial::Polynomial;
    let n = xs.len();
    require(
        n >= 3 && next.len() == n + 1 && next.iter().all(|&i| i <= n),
        "supply d+1 distinct coordinates and d+2 zero-based successors",
    )?;
    let target = |j: usize| xs.get(j).cloned().unwrap_or_else(|| 0.into());
    let a = Polynomial::interpolate(
        xs,
        &next[..n].iter().map(|&j| target(j)).collect::<Vec<_>>(),
    )?;
    let b = Polynomial::interpolate(
        xs,
        &next[..n]
            .iter()
            .map(|&j| Q::from(i64::from(j == n)))
            .collect::<Vec<_>>(),
    )?;
    let rhs = if next[n] == n {
        Polynomial::x()
    } else {
        Polynomial::new(vec![target(next[n])])
    };
    let eq = a.add(&Polynomial::x().mul(&b)).sub(&rhs);
    Ok((a, b, eq))
}

/// Shuffle coordinate and shape orders reproducibly, without storing their product.
pub fn shuffle_scan<T, U>(seed: u64, grid: &mut [T], rows: &mut [U]) {
    let mut rng = crate::moment::Rng(seed);
    rng.shuffle(grid);
    rng.shuffle(rows);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn branches_are_not_repeated() {
        let points = vec![0.into(), 1.into(), 2.into(), 3.into()];
        let successors = vec![0.into(), 0.into(), 1.into(), 1.into()];
        let p = Portrait {
            polynomial: "x",
            degree: 2,
            points: &points,
            successors: &successors,
            complete: false,
        };
        let text = p.text(false, false).unwrap();
        assert_eq!(text.matches("2\n").count(), 1);
        assert!(p.dot().unwrap().contains("lower bound"));
    }
}
